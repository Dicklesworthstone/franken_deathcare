//! `GATE-TAPE-01 (f)` planted forecast-ledger faults (`BD-037`).
//!
//! Four of the twelve planted faults are forecast-ledger defects, caught by the real guards in
//! [`ForecastRegistry`]: `221 RegisteredAfterAvailability` in `register` (two `backdated/*`
//! variants) and `226 PooledAuthorsOrLanes` in `score_lane_author` (two `cross-domain-pooled/*`
//! variants). The other eight are snapshot defects caught in the `fdcare-ingest` closure
//! (`fdcare_ingest::faults`); `xtask tape-faults` composes both stages in the documented guard
//! order `250 -> 251 -> 252 -> 221 -> 234 -> 226`.
//!
//! The stage ([`run_ledger_stage`]) runs a clean Sim-world cycle on an in-memory store and plants
//! the requested faults into it:
//!
//! 1. **register**: a `seasonal-naive` baseline and a witnessed `ProspectivePrimary`
//!    (`hier-sim-v1`) on each of the two gate lanes (`wonder-provisional-residence`,
//!    `cpi-segd02`), all a week before the cutoff; then each planted `backdated/*` registration;
//! 2. **capture + resolve** (only when gate captures are supplied, i.e. the ingest stage passed):
//!    one first-capture tape entry per gate lane built from the committed gate rows, then both
//!    primaries and the WONDER baseline resolved from tape;
//! 3. **score**: the clean single-author, single-lane requests, then each planted pooled request.
//!
//! Every refused call is measured against the store before and after it ([`LedgerFootprint`]):
//! a refusal appends no store operation and moves no head.

use std::fmt;

use fdcare_core::ids::{
    ClaimId, Digest32, ForecastId, MeasurandId, ModelFamilyId, VintageRef, WorldKind,
};
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::time::DcInstant;

use crate::forecast::{
    CutoffRule, ErrorAllocation, ErrorAllocationMethod, FiltrationSpec, ForecastDistribution,
    ForecastPurpose, ForecastRecord, ForecastRefusal, ForecastRegistry, GuaranteeScope,
    LambdaRange, LedgerGuard, LossTransform, NullContract, NullDirection, Principal, PrincipalKind,
    Ratio, RegistrationRule, ScoringRule, SegmentKey, SlotId, TestRegime, UpdateBlock,
    WitnessReceiptId, WitnessTimeBound,
};
use crate::ledger::{
    CellId, CommittedHead, InMemoryFaultStore, LedgerWriter, RecordTime, Store, VecTraceSink,
};
use crate::tape::{
    LaneState, QuestionId, ResolutionKind, Section10Lane, SnapshotId, SourceManifestRef,
    StalenessMonitor, TapeEntry, TapeEntryId, TapeRegistry,
};

/// Availability cutoff lower bound of every stage forecast: 2026-11-30T11:00:00Z, one hour before
/// the Day-1 fixture's first capture.
pub const CUTOFF_LO_SECS: i64 = 1_796_036_400;

/// Clean registrations happen a week before the cutoff.
pub const CLEAN_REGISTRATION_SECS: i64 = CUTOFF_LO_SECS - 7 * 86_400;

const WORLD: WorldKind = WorldKind::Sim;
const BASELINE_NAME: &str = "seasonal-naive";
const MODEL_ID: &str = "hier-sim-v1";
const CLOCK: &str = "sim-clock";

/// The two gate lanes, in order.
pub const GATE_LANES: [Section10Lane; 2] = [
    Section10Lane::WonderProvisionalResidence,
    Section10Lane::CpiSegd02,
];

/// One planted forecast-ledger fault. Each is a different defect; two per kind.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LedgerFault {
    /// A `ProspectivePrimary` whose record claims a pre-cutoff `registered_at`, but whose ledger
    /// record clock says it was written after the cutoff.
    RegisteredAfterAvailability,
    /// A `ProspectivePrimary` recorded an hour before the cutoff whose independent witness window
    /// extends past it.
    WitnessOverlapsCutoff,
    /// One score pooling the WONDER baseline author with the model author on one lane.
    PooledAuthors,
    /// One score pooling the model's US-mortality lane with its CPI prices lane.
    PooledLanes,
}

impl LedgerFault {
    /// Every ledger fault, in catalog order.
    pub const ALL: [Self; 4] = [
        Self::RegisteredAfterAvailability,
        Self::WitnessOverlapsCutoff,
        Self::PooledAuthors,
        Self::PooledLanes,
    ];

    /// Fault id, `<kind>/<variant>`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::RegisteredAfterAvailability => "backdated/registered-after-availability",
            Self::WitnessOverlapsCutoff => "backdated/witness-overlaps-cutoff",
            Self::PooledAuthors => "cross-domain-pooled/pooled-authors",
            Self::PooledLanes => "cross-domain-pooled/pooled-lanes",
        }
    }

    /// Fault kind (the part of [`Self::id`] before `/`).
    #[must_use]
    pub fn kind(self) -> &'static str {
        self.id().split_once('/').map_or(self.id(), |(k, _)| k)
    }

    /// Fault variant (the part of [`Self::id`] after `/`).
    #[must_use]
    pub fn variant(self) -> &'static str {
        self.id().split_once('/').map_or(self.id(), |(_, v)| v)
    }

    /// The guard expected to refuse this fault.
    #[must_use]
    pub const fn guard(self) -> LedgerGuard {
        match self {
            Self::RegisteredAfterAvailability | Self::WitnessOverlapsCutoff => {
                LedgerGuard::RegisteredBeforeCutoff
            }
            Self::PooledAuthors | Self::PooledLanes => LedgerGuard::SingleAuthorLane,
        }
    }

    /// Expected refusal code (`221` or `226`).
    #[must_use]
    pub const fn expected_code(self) -> u16 {
        self.guard().code()
    }

    /// Parse a fault id.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.id() == id)
    }
}

/// A committed gate row handed over by the ingest stage, as a first-capture tape entry input.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GateCapture {
    pub lane: Section10Lane,
    pub vintage: String,
    pub population_vintage: Option<String>,
    pub content_digest: Digest32,
    pub terms_digest: Digest32,
    pub captured: DcInstant,
}

/// The stage could not be set up (a clean step failed for a reason other than a planted fault).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LedgerSetupError {
    pub detail: String,
}

impl fmt::Display for LedgerSetupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "tape-fault ledger stage setup failed: {}", self.detail)
    }
}

fn setup<E: fmt::Debug>(what: &'static str) -> impl FnOnce(E) -> LedgerSetupError {
    move |e| LedgerSetupError {
        detail: format!("{what}: {e:?}"),
    }
}

/// Where in the stage a refusal was raised.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LedgerPhase {
    Register,
    Capture,
    Resolve,
    Score,
}

impl LedgerPhase {
    /// Stable label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Register => "register",
            Self::Capture => "capture",
            Self::Resolve => "resolve",
            Self::Score => "score",
        }
    }
}

/// What a refused call left in the store, measured before and after it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct LedgerFootprint {
    pub ops_appended: usize,
    pub segment_bytes_appended: usize,
    pub head_moved: bool,
}

impl LedgerFootprint {
    /// Whether the refused call persisted anything.
    #[must_use]
    pub const fn persisted(self) -> bool {
        self.ops_appended != 0 || self.segment_bytes_appended != 0 || self.head_moved
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct StoreMark {
    ops: usize,
    segment_bytes: usize,
    heads: [Option<CommittedHead>; 2],
}

/// A refusal raised by a real ledger guard, rendered through the embedded refusal catalogue.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LedgerRefusalReport {
    pub faults: Vec<LedgerFault>,
    pub phase: LedgerPhase,
    pub code: u16,
    pub name: String,
    pub exit_code: u8,
    pub fix: String,
    pub detail: String,
    pub persisted: LedgerFootprint,
}

/// A clean score request that passed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScoredRequest {
    pub lane: String,
    pub author: String,
    pub forecasts: usize,
    pub mean_proper_loss_ppm: i64,
}

/// Every step the stage ran passed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LedgerPassReport {
    pub faults: Vec<LedgerFault>,
    pub registrations: usize,
    /// `false` when no gate captures were supplied (registration-only run).
    pub scoring_ran: bool,
    pub captures: usize,
    pub resolutions: usize,
    pub scored: Vec<ScoredRequest>,
}

/// Result of one ledger stage run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LedgerStageOutcome {
    Passed(LedgerPassReport),
    Refused(LedgerRefusalReport),
}

enum Stop {
    Refused(LedgerPhase, Box<ForecastRefusal>, LedgerFootprint),
    Setup(LedgerSetupError),
}

impl From<LedgerSetupError> for Stop {
    fn from(e: LedgerSetupError) -> Self {
        Self::Setup(e)
    }
}

/// Run the ledger stage with `faults` planted. `captures` are the committed gate rows from the
/// ingest stage; `None` runs the registration phase only (the ingest stage refused at `234`, which
/// orders after `221`).
pub fn run_ledger_stage(
    faults: &[LedgerFault],
    captures: Option<&[GateCapture]>,
) -> Result<LedgerStageOutcome, LedgerSetupError> {
    run_ledger_stage_with(faults, captures, ForecastRegistry::new(WORLD))
}

fn run_ledger_stage_with(
    faults: &[LedgerFault],
    captures: Option<&[GateCapture]>,
    fcst: ForecastRegistry,
) -> Result<LedgerStageOutcome, LedgerSetupError> {
    let mut planted = faults.to_vec();
    planted.sort();
    planted.dedup();
    let mut stage = LedgerStage::open(fcst)?;
    match stage.run(&planted, captures) {
        Ok(report) => Ok(LedgerStageOutcome::Passed(LedgerPassReport {
            faults: planted,
            ..report
        })),
        Err(Stop::Refused(phase, err, persisted)) => {
            let refusal = err
                .to_refusal(RefusalCatalog::embedded_m0())
                .map_err(setup("render refusal through the catalogue"))?;
            Ok(LedgerStageOutcome::Refused(LedgerRefusalReport {
                faults: planted,
                phase,
                code: refusal.code().as_u16(),
                name: refusal.name().to_owned(),
                exit_code: refusal.exit().as_u8(),
                fix: refusal.fix_hint().to_owned(),
                detail: err.to_string(),
                persisted,
            }))
        }
        Err(Stop::Setup(e)) => Err(e),
    }
}

/// A committed first capture: its lane, vintage and tape entry.
type Captured = (Section10Lane, VintageRef, TapeEntryId);

struct Clean {
    baselines: Vec<ForecastId>,
    primaries: Vec<ForecastId>,
}

struct LedgerStage {
    store: InMemoryFaultStore,
    sink: VecTraceSink,
    fcst_writer: LedgerWriter,
    tape_writer: LedgerWriter,
    tape: TapeRegistry,
    fcst: ForecastRegistry,
    clean: Clean,
    registrations: usize,
}

fn instant(secs: i64) -> Result<DcInstant, LedgerSetupError> {
    DcInstant::from_secs(secs).map_err(setup("instant"))
}

fn record_time(secs: i64) -> Result<RecordTime, LedgerSetupError> {
    RecordTime::new(secs * 1_000_000, CLOCK, 0).map_err(setup("record time"))
}

const fn question(lane: Section10Lane) -> &'static str {
    match lane {
        Section10Lane::CpiSegd02 => "q-tape-f-cpi-2026-10",
        _ => "q-tape-f-wonder-2026-10",
    }
}

const fn subject(lane: Section10Lane) -> (&'static str, &'static str, &'static str) {
    match lane {
        Section10Lane::CpiSegd02 => ("cpi.funeral-expenses.index", "monthly-index", "US"),
        _ => (
            "deaths.provisional.residence",
            "monthly-deaths",
            "US-TX-48201",
        ),
    }
}

fn null_contract() -> Result<NullContract, LedgerSetupError> {
    Ok(NullContract {
        filtration: FiltrationSpec::conditional("F_{t-1}: prior releases & vintage tape")
            .map_err(setup("filtration"))?,
        direction: NullDirection::AtMost { mu0_ppm: 500_000 },
        update_block: UpdateBlock::new("county-month", 1).map_err(setup("update block"))?,
        loss_transform: LossTransform::bounded("scaled-log-loss-diff")
            .map_err(setup("loss transform"))?,
        lambda: LambdaRange::new(0, 500_000).map_err(setup("lambda"))?,
        scope: GuaranteeScope::SingleLane,
        allocation: ErrorAllocation::new(500, ErrorAllocationMethod::SingleTest)
            .map_err(setup("allocation"))?,
    })
}

fn forecast(
    lane: Section10Lane,
    slot: &str,
    author_kind: PrincipalKind,
    author_id: &str,
    purpose: ForecastPurpose,
    registered_secs: i64,
    probs_ppm: Vec<u32>,
) -> Result<ForecastRecord, LedgerSetupError> {
    let author = Principal::new(author_kind, author_id).map_err(setup("author"))?;
    let (measurand, estimand, region) = subject(lane);
    Ok(ForecastRecord {
        question: QuestionId::parse(question(lane)).map_err(setup("question"))?,
        slot: SlotId::parse(slot).map_err(setup("slot"))?,
        author: author.clone(),
        lane: lane.lane_id(),
        segment: SegmentKey {
            family: ModelFamilyId::mint("sim-hier-v1").map_err(setup("family"))?,
            estimand: estimand.to_owned(),
            lane: lane.lane_id(),
            region: region.to_owned(),
            horizon_days: 30,
            author,
        },
        measurand: MeasurandId::mint(measurand).map_err(setup("measurand"))?,
        world: WORLD,
        purpose,
        test_regime: TestRegime::SequentialEProcess,
        registration_rule: RegistrationRule::Strict,
        cutoff_rule: CutoffRule::StrictValidStart(instant(CUTOFF_LO_SECS)?),
        outcome_rule: lane.default_outcome_rule(),
        scoring_rule: ScoringRule::Log {
            min_mass: Ratio::new(1, 100).map_err(setup("min mass"))?,
        },
        null_contract: null_contract()?,
        required_baselines: vec![BASELINE_NAME.to_owned()],
        min_resolved_epochs_for_precision: 1,
        min_clusters_for_precision: 1,
        distribution: ForecastDistribution::categorical_ppm(probs_ppm)
            .map_err(setup("distribution"))?,
        registered_at: instant(registered_secs)?,
        code_digest: Digest32::blake3(b"tape-faults-sim-code-v1"),
        config_digest: Digest32::blake3(b"tape-faults-sim-cfg-v1"),
    })
}

fn witness(id: &str, lo_secs: i64, hi_secs: i64) -> Result<WitnessTimeBound, LedgerSetupError> {
    Ok(WitnessTimeBound {
        receipt_id: WitnessReceiptId::parse(id).map_err(setup("witness id"))?,
        accepted_lo: instant(lo_secs)?,
        accepted_hi: instant(hi_secs)?,
        detached_token_digest: Digest32::blake3(id.as_bytes()),
        verified: true,
    })
}

fn baseline_purpose() -> ForecastPurpose {
    ForecastPurpose::Baseline {
        baseline_name: BASELINE_NAME.to_owned(),
    }
}

/// The planted registration (record, witness, record clock) for a `backdated/*` fault.
fn planted_registration(
    fault: LedgerFault,
) -> Result<Option<(ForecastRecord, Option<WitnessTimeBound>, RecordTime)>, LedgerSetupError> {
    match fault {
        LedgerFault::RegisteredAfterAvailability => {
            // The record claims the clean registration week; the ledger clock says otherwise.
            let rec = forecast(
                Section10Lane::WonderProvisionalResidence,
                "slot-backdated",
                PrincipalKind::Model,
                MODEL_ID,
                ForecastPurpose::ProspectivePrimary,
                CLEAN_REGISTRATION_SECS + 20,
                vec![650_000, 350_000],
            )?;
            Ok(Some((rec, None, record_time(CUTOFF_LO_SECS + 60)?)))
        }
        LedgerFault::WitnessOverlapsCutoff => {
            let at = CUTOFF_LO_SECS - 3_600;
            let rec = forecast(
                Section10Lane::CpiSegd02,
                "slot-overlap",
                PrincipalKind::Model,
                MODEL_ID,
                ForecastPurpose::ProspectivePrimary,
                at,
                vec![600_000, 400_000],
            )?;
            let w = witness("wit-tape-f-overlap", at + 10, CUTOFF_LO_SECS + 600)?;
            Ok(Some((rec, Some(w), record_time(at)?)))
        }
        LedgerFault::PooledAuthors | LedgerFault::PooledLanes => Ok(None),
    }
}

impl LedgerStage {
    fn open(fcst: ForecastRegistry) -> Result<Self, LedgerSetupError> {
        let mut store = InMemoryFaultStore::default();
        let mut sink = VecTraceSink::new();
        let fcst_writer = LedgerWriter::open(&mut store, WORLD, CellId::Forecast, 1, &mut sink)
            .map_err(setup("open CELL-FCST writer"))?;
        let tape_writer = LedgerWriter::open(&mut store, WORLD, CellId::Tape, 1, &mut sink)
            .map_err(setup("open CELL-TAPE writer"))?;
        Ok(Self {
            store,
            sink,
            fcst_writer,
            tape_writer,
            tape: TapeRegistry::new(WORLD),
            fcst,
            clean: Clean {
                baselines: Vec::new(),
                primaries: Vec::new(),
            },
            registrations: 0,
        })
    }

    fn run(
        &mut self,
        planted: &[LedgerFault],
        captures: Option<&[GateCapture]>,
    ) -> Result<LedgerPassReport, Stop> {
        self.register_clean()?;
        for &fault in planted {
            self.attempt_registration(fault)?;
        }
        let Some(captures) = captures else {
            return Ok(self.report(false, 0, 0, Vec::new()));
        };
        let (entries, now) = self.capture(captures)?;
        let resolutions = self.resolve_clean(&entries, now)?;
        let scored = self.score_clean(now)?;
        for &fault in planted {
            self.attempt_scoring(fault, now)?;
        }
        Ok(self.report(true, entries.len(), resolutions, scored))
    }

    fn report(
        &self,
        scoring_ran: bool,
        captures: usize,
        resolutions: usize,
        scored: Vec<ScoredRequest>,
    ) -> LedgerPassReport {
        LedgerPassReport {
            faults: Vec::new(),
            registrations: self.registrations,
            scoring_ran,
            captures,
            resolutions,
            scored,
        }
    }

    fn mark(&self) -> StoreMark {
        let head = |cell| self.store.read_committed_head(WORLD, cell).ok().flatten();
        StoreMark {
            ops: self.store.op_log().len(),
            segment_bytes: self
                .store
                .raw_segment_bytes(WORLD, CellId::Forecast, 1)
                .len()
                + self.store.raw_segment_bytes(WORLD, CellId::Tape, 1).len(),
            heads: [head(CellId::Forecast), head(CellId::Tape)],
        }
    }

    fn footprint(&self, before: &StoreMark) -> LedgerFootprint {
        let after = self.mark();
        LedgerFootprint {
            ops_appended: after.ops.saturating_sub(before.ops),
            segment_bytes_appended: after.segment_bytes.saturating_sub(before.segment_bytes),
            head_moved: after.heads != before.heads,
        }
    }

    fn register(
        &mut self,
        record: ForecastRecord,
        witness: Option<WitnessTimeBound>,
        recorded: RecordTime,
    ) -> Result<ForecastId, Stop> {
        let before = self.mark();
        match self.fcst.register(
            &mut self.store,
            &mut self.fcst_writer,
            record,
            witness,
            recorded,
            &mut self.sink,
        ) {
            Ok(committed) => {
                self.registrations += 1;
                Ok(committed.forecast_id)
            }
            Err(e) => Err(Stop::Refused(
                LedgerPhase::Register,
                Box::new(e),
                self.footprint(&before),
            )),
        }
    }

    fn register_clean(&mut self) -> Result<(), Stop> {
        let t = CLEAN_REGISTRATION_SECS;
        for lane in GATE_LANES {
            let base = forecast(
                lane,
                "slot-base",
                PrincipalKind::Baseline,
                BASELINE_NAME,
                baseline_purpose(),
                t,
                vec![500_000, 500_000],
            )?;
            let id = self.register(base, None, record_time(t)?)?;
            self.clean.baselines.push(id);
            let prim = forecast(
                lane,
                "slot-primary",
                PrincipalKind::Model,
                MODEL_ID,
                ForecastPurpose::ProspectivePrimary,
                t + 10,
                vec![700_000, 300_000],
            )?;
            let wit = witness(&format!("wit-tape-f-{}", lane.slug()), t + 10, t + 15)?;
            let id = self.register(prim, Some(wit), record_time(t)?)?;
            self.clean.primaries.push(id);
        }
        Ok(())
    }

    fn attempt_registration(&mut self, fault: LedgerFault) -> Result<(), Stop> {
        if let Some((record, witness, recorded)) = planted_registration(fault)? {
            self.register(record, witness, recorded)?;
        }
        Ok(())
    }

    fn capture(&mut self, captures: &[GateCapture]) -> Result<(Vec<Captured>, DcInstant), Stop> {
        let mut entries = Vec::with_capacity(GATE_LANES.len());
        let mut latest = instant(CUTOFF_LO_SECS)?;
        for lane in GATE_LANES {
            let Some(c) = captures.iter().find(|c| c.lane == lane) else {
                return Err(LedgerSetupError {
                    detail: format!("no gate capture for lane {}", lane.slug()),
                }
                .into());
            };
            if c.captured <= instant(CUTOFF_LO_SECS)? {
                return Err(LedgerSetupError {
                    detail: format!("gate capture for {} precedes the cutoff", lane.slug()),
                }
                .into());
            }
            let vintage = VintageRef::mint(&c.vintage).map_err(setup("capture vintage"))?;
            let snapshot = SnapshotId::parse("gate-first").map_err(setup("snapshot id"))?;
            let manifest_digest = SourceManifestRef {
                source: lane.source_id(),
                vintage: vintage.clone(),
                snapshot: snapshot.clone(),
                captured: c.captured,
                content_digest: c.content_digest,
                terms_digest: c.terms_digest,
                endpoint_url: lane.default_endpoint_url().to_owned(),
            }
            .manifest_digest()
            .map_err(setup("manifest digest"))?;
            let population_vintage = match &c.population_vintage {
                Some(p) => Some(VintageRef::mint(p).map_err(setup("population vintage"))?),
                None => None,
            };
            let entry = TapeEntry {
                source: lane.source_id(),
                lane: lane.lane_id(),
                vintage: vintage.clone(),
                population_vintage,
                snapshot,
                manifest_digest,
                content_digest: c.content_digest,
                terms_digest: c.terms_digest,
                captured: c.captured,
                release_available_lo: c.captured,
                endpoint_url: lane.default_endpoint_url().to_owned(),
                lane_state: LaneState::Live,
            };
            let before = self.mark();
            let recorded =
                RecordTime::new(c.captured.as_micros(), CLOCK, 0).map_err(setup("record time"))?;
            let committed = self
                .tape
                .append_entry(
                    &mut self.store,
                    &mut self.tape_writer,
                    entry,
                    recorded,
                    &mut self.sink,
                )
                .map_err(|e| {
                    Stop::Refused(
                        LedgerPhase::Capture,
                        Box::new(e.into()),
                        self.footprint(&before),
                    )
                })?;
            latest = latest.max(c.captured);
            entries.push((lane, vintage, committed.entry_id));
        }
        let now = DcInstant::from_micros(latest.as_micros() + 600 * 1_000_000);
        Ok((entries, now))
    }

    fn monitor(lane: Section10Lane) -> Result<StalenessMonitor, LedgerSetupError> {
        StalenessMonitor::new(lane.default_max_age()).map_err(setup("staleness monitor"))
    }

    fn resolve_clean(&mut self, entries: &[Captured], now: DcInstant) -> Result<usize, Stop> {
        // Both primaries, plus the WONDER baseline (so a pooled-authors request is resolvable).
        let mut targets: Vec<(usize, ForecastId)> =
            self.clean.primaries.iter().cloned().enumerate().collect();
        targets.push((0, self.clean.baselines[0].clone()));
        let mut resolved = 0;
        for (lane_idx, fid) in targets {
            let (lane, vintage, entry_id) = &entries[lane_idx];
            let claim = ClaimId::from_digest(Digest32::blake3(
                format!("tape-f-outcome:{}", lane.slug()).as_bytes(),
            ));
            let before = self.mark();
            self.fcst
                .resolve_from_tape(
                    &mut self.store,
                    &mut self.fcst_writer,
                    &mut self.tape_writer,
                    &mut self.tape,
                    &fid,
                    vintage,
                    *entry_id,
                    claim,
                    Some(0),
                    ResolutionKind::First,
                    now,
                    Self::monitor(*lane)?,
                    RecordTime::new(now.as_micros(), CLOCK, 0).map_err(setup("record time"))?,
                    &mut self.sink,
                )
                .map_err(|e| {
                    Stop::Refused(LedgerPhase::Resolve, Box::new(e), self.footprint(&before))
                })?;
            resolved += 1;
        }
        Ok(resolved)
    }

    fn score(
        &mut self,
        ids: &[ForecastId],
        lane: Section10Lane,
        now: DcInstant,
    ) -> Result<ScoredRequest, Stop> {
        let before = self.mark();
        let monitor = Self::monitor(lane)?;
        let report = self
            .fcst
            .score_lane_author(&self.tape, ids, now, monitor, &mut self.sink)
            .map_err(|e| Stop::Refused(LedgerPhase::Score, Box::new(e), self.footprint(&before)))?;
        Ok(ScoredRequest {
            lane: report.lane.to_string(),
            author: report.author.canonical_label(),
            forecasts: ids.len(),
            mean_proper_loss_ppm: report.mean_proper_loss_ppm,
        })
    }

    fn score_clean(&mut self, now: DcInstant) -> Result<Vec<ScoredRequest>, Stop> {
        let p = self.clean.primaries.clone();
        let b = self.clean.baselines.clone();
        Ok(vec![
            self.score(&p[..1], GATE_LANES[0], now)?,
            self.score(&p[1..2], GATE_LANES[1], now)?,
            self.score(&b[..1], GATE_LANES[0], now)?,
        ])
    }

    fn attempt_scoring(&mut self, fault: LedgerFault, now: DcInstant) -> Result<(), Stop> {
        let ids = match fault {
            LedgerFault::PooledAuthors => {
                vec![
                    self.clean.baselines[0].clone(),
                    self.clean.primaries[0].clone(),
                ]
            }
            LedgerFault::PooledLanes => {
                vec![
                    self.clean.primaries[0].clone(),
                    self.clean.primaries[1].clone(),
                ]
            }
            LedgerFault::RegisteredAfterAvailability | LedgerFault::WitnessOverlapsCutoff => {
                return Ok(());
            }
        };
        self.score(&ids, GATE_LANES[0], now).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stand-ins for the Day-1 fixture's committed gate rows (`fdcare_ingest::faults`): the same
    /// vintages, payload and terms digests and fetch instants as `run_fixture_snapshot_set`.
    fn day1_captures() -> Vec<GateCapture> {
        vec![
            GateCapture {
                lane: Section10Lane::WonderProvisionalResidence,
                vintage: "2026-10-provisional".to_owned(),
                population_vintage: Some("PEP-2025".to_owned()),
                content_digest: Digest32::blake3(
                    b"county_fips\tmonth\tdeaths\n48201\t2026-10\t2410\n48001\t2026-10\tSuppressed\n",
                ),
                terms_digest: Digest32::blake3(b"CDC WONDER terms v1"),
                captured: DcInstant::from_micros(1_796_040_000_000_000),
            },
            GateCapture {
                lane: Section10Lane::CpiSegd02,
                vintage: "2026-10".to_owned(),
                population_vintage: None,
                content_digest: Digest32::blake3(
                    b"{\"seriesID\":\"CUUR0000SEGD02\",\"period\":\"M10\",\"value\":\"332.4\"}\n",
                ),
                terms_digest: Digest32::blake3(b"BLS Public API v1 terms"),
                captured: DcInstant::from_micros(1_796_040_002_000_000),
            },
        ]
    }

    fn run_with(
        faults: &[LedgerFault],
        captures: Option<&[GateCapture]>,
        fcst: ForecastRegistry,
    ) -> LedgerStageOutcome {
        run_ledger_stage_with(faults, captures, fcst)
            .unwrap_or_else(|e| panic!("setup failed for {faults:?}: {e}"))
    }

    fn refused(outcome: LedgerStageOutcome, what: &str) -> LedgerRefusalReport {
        match outcome {
            LedgerStageOutcome::Refused(r) => r,
            LedgerStageOutcome::Passed(p) => panic!("{what} unexpectedly passed: {p:?}"),
        }
    }

    fn passed(outcome: LedgerStageOutcome, what: &str) -> LedgerPassReport {
        match outcome {
            LedgerStageOutcome::Passed(p) => p,
            LedgerStageOutcome::Refused(r) => panic!("{what} unexpectedly refused: {r:?}"),
        }
    }

    fn assert_catalog(r: &LedgerRefusalReport, code: u16) {
        let entry = RefusalCatalog::embedded_m0()
            .get_active(code)
            .expect("catalog entry");
        assert_eq!(r.code, code, "{r:?}");
        assert_eq!(r.name, entry.name, "{r:?}");
        assert_eq!(r.exit_code, entry.exit.as_u8(), "{r:?}");
        assert_eq!(r.fix, entry.fix_hint, "{r:?}");
        assert!(!r.fix.trim().is_empty());
        assert!(!r.persisted.persisted(), "refusal persisted: {r:?}");
    }

    #[test]
    fn fault_catalog_is_two_distinct_variants_per_kind() {
        for g in LedgerGuard::ORDER {
            let of: Vec<_> = LedgerFault::ALL.iter().filter(|f| f.guard() == g).collect();
            assert_eq!(of.len(), 2, "{g:?}");
            assert_eq!(of[0].kind(), of[1].kind());
            assert_ne!(of[0].variant(), of[1].variant());
        }
        for f in LedgerFault::ALL {
            assert_eq!(LedgerFault::from_id(f.id()), Some(f));
        }
    }

    #[test]
    fn positive_control_registers_resolves_and_scores() {
        let caps = day1_captures();
        let p = passed(
            run_ledger_stage(&[], Some(&caps)).expect("setup"),
            "control",
        );
        assert_eq!(p.registrations, 4);
        assert!(p.scoring_ran);
        assert_eq!(p.captures, 2);
        assert_eq!(p.resolutions, 3);
        assert_eq!(p.scored.len(), 3);
        assert_eq!(p.scored[0].lane, "wonder-provisional-residence");
        assert_eq!(p.scored[1].lane, "cpi-segd02");
        let reg_only = passed(
            run_ledger_stage(&[], None).expect("setup"),
            "registration only",
        );
        assert!(!reg_only.scoring_ran);
        assert_eq!(reg_only.registrations, 4);
    }

    #[test]
    fn each_planted_fault_is_refused_by_its_real_guard_without_persisting() {
        let caps = day1_captures();
        for f in LedgerFault::ALL {
            let r = refused(run_ledger_stage(&[f], Some(&caps)).expect("setup"), f.id());
            assert_catalog(&r, f.expected_code());
            let phase = match f.guard() {
                LedgerGuard::RegisteredBeforeCutoff => LedgerPhase::Register,
                LedgerGuard::SingleAuthorLane => LedgerPhase::Score,
            };
            assert_eq!(r.phase, phase, "{}", f.id());
        }
    }

    #[test]
    fn refused_registration_retries_refuse_again_not_as_an_amendment() {
        for f in [
            LedgerFault::RegisteredAfterAvailability,
            LedgerFault::WitnessOverlapsCutoff,
        ] {
            let mut stage = LedgerStage::open(ForecastRegistry::new(WORLD)).expect("open");
            assert!(stage.register_clean().is_ok());
            let ops = stage.store.op_log().len();
            for attempt in 0..2 {
                match stage.attempt_registration(f) {
                    Err(Stop::Refused(LedgerPhase::Register, e, fp)) => {
                        assert_eq!(e.code(), 221, "{} attempt {attempt}", f.id());
                        assert!(!fp.persisted());
                    }
                    _ => panic!("{} attempt {attempt} was not refused 221", f.id()),
                }
            }
            assert_eq!(stage.store.op_log().len(), ops, "{}", f.id());
        }
        // Whole-stage reruns are deterministic.
        let caps = day1_captures();
        for f in LedgerFault::ALL {
            let a = run_ledger_stage(&[f], Some(&caps)).expect("setup");
            let b = run_ledger_stage(&[f, f], Some(&caps)).expect("setup");
            assert_eq!(a, b, "{}", f.id());
        }
    }

    #[test]
    fn registration_phase_orders_before_scoring() {
        let caps = day1_captures();
        let r = refused(
            run_ledger_stage(
                &[LedgerFault::PooledLanes, LedgerFault::WitnessOverlapsCutoff],
                Some(&caps),
            )
            .expect("setup"),
            "combo",
        );
        assert_catalog(&r, 221);
        // Without captures (ingest refused at 234) only registration runs: pooled requests pass.
        for f in [LedgerFault::PooledAuthors, LedgerFault::PooledLanes] {
            passed(run_ledger_stage(&[f], None).expect("setup"), f.id());
        }
    }

    #[test]
    fn disabling_one_guard_lets_exactly_its_two_faults_through() {
        let caps = day1_captures();
        for g in LedgerGuard::ORDER {
            let fresh = || ForecastRegistry::with_guard_disabled(WORLD, g);
            let control = passed(
                run_with(&[], Some(&caps), fresh()),
                "control under mutation",
            );
            // The ingest-stage faults see exactly this ledger: unchanged by the mask.
            assert_eq!(
                control,
                passed(
                    run_ledger_stage(&[], Some(&caps)).expect("setup"),
                    "control"
                )
            );
            passed(
                run_with(&[], None, fresh()),
                "registration-only under mutation",
            );
            for f in LedgerFault::ALL {
                let outcome = run_with(&[f], Some(&caps), fresh());
                if f.guard() == g {
                    passed(outcome, f.id());
                } else {
                    assert_catalog(&refused(outcome, f.id()), f.expected_code());
                }
            }
        }
    }
}
