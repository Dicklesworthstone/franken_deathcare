//! One authenticated cut for forecast registrations, witness evidence and source outcomes.

use std::collections::{BTreeMap, BTreeSet};

use super::{ForecastRefusal, ForecastRegistry, LaneScoreReport};
use crate::ledger::{Anchor, CellId, LedgerReader, LedgerRefusal, Store, TraceSink};
use crate::tape::{StalenessMonitor, TapeRegistry};
use fdcare_core::ids::{ForecastId, WorldKind};
use fdcare_core::time::DcInstant;

/// Immutable forecast and tape projections reconstructed at the same verified cut.
///
/// Latest-head projections opened separately can disagree if another writer commits
/// between reads. A score attributed to an anchor must instead derive its registration,
/// witness, first outcome and source freshness from that anchor's prefixes. This view
/// authenticates every named cell and its dependencies before exposing either projection.
/// No writes, witness requests or caller-supplied observations are involved.
#[derive(Debug)]
pub struct ForecastScoringView {
    anchor: Anchor,
    forecasts: ForecastRegistry,
    tape: TapeRegistry,
    times: BTreeMap<(CellId, u64), EvidenceTime>,
}

#[derive(Debug)]
struct EvidenceTime {
    upper_micros: i128,
    dependencies: Vec<(CellId, u64)>,
}

fn require_available(now: DcInstant, upper_micros: i128) -> Result<(), ForecastRefusal> {
    if i128::from(now.as_micros()) < upper_micros {
        return Err(ForecastRefusal::NonCanonicalScalar {
            field: "score.evaluation_time".into(),
            detail: "evaluation time precedes the scoring evidence's availability bound".into(),
        });
    }
    Ok(())
}

impl ForecastScoringView {
    /// Open an existing dependency-closed cut. Later registrations, witnesses,
    /// resolutions and tape entries cannot enter the resulting scoring view.
    ///
    /// A registration-only cut may omit CELL-TAPE. Its tape projection is empty,
    /// so the absence of capture evidence cannot be repaired by reading today's head.
    /// A cut that omits a required tape dependency refuses `232` during authentication.
    pub fn open_at_anchor<S: Store>(
        store: &mut S,
        world: WorldKind,
        anchor: &Anchor,
        sink: &mut dyn TraceSink,
    ) -> Result<Self, ForecastRefusal> {
        let forecasts = ForecastRegistry::open_at_anchor(store, world, anchor, sink)?;
        let tape = if anchor.hwm(CellId::Tape).is_some() {
            TapeRegistry::open_at_anchor(store, world, anchor, sink)?
        } else {
            TapeRegistry::new(world)
        };
        // Preserve the committed clocks as well as the semantic source clocks. A
        // result recorded later than its source observation is unavailable before
        // that publication; uncertainty is checked without saturating an overflow.
        let reader = LedgerReader::new(world);
        let mut times = BTreeMap::new();
        for &(cell, _, _) in &anchor.0 {
            for record in reader.read_at_anchor(store, cell, anchor, sink)? {
                times.insert(
                    (cell, record.seq),
                    EvidenceTime {
                        upper_micros: i128::from(record.recorded.instant_us)
                            + i128::from(record.recorded.evidence.offset_bound_us),
                        dependencies: record.deps,
                    },
                );
            }
        }
        Ok(Self {
            anchor: anchor.clone(),
            forecasts,
            tape,
            times,
        })
    }

    /// The exact authenticated cut carried by this view and its derived reports.
    #[must_use]
    pub const fn anchor(&self) -> &Anchor {
        &self.anchor
    }

    /// Registrations, witnesses and outcomes visible at this cut.
    #[must_use]
    pub const fn forecasts(&self) -> &ForecastRegistry {
        &self.forecasts
    }

    /// Captures and lane state visible at this cut, never a separately opened head.
    #[must_use]
    pub const fn tape(&self) -> &TapeRegistry {
        &self.tape
    }

    /// Reject evaluation times preceding the selected forecast's evidence (`248`).
    /// The exact availability boundary is allowed. This checks source and witness
    /// clocks plus committed record upper bounds, including transitive dependencies.
    /// A later lane capture used to establish freshness is also part of the basis.
    /// This guard never selects a different cut or rewrites a stored observation.
    pub fn validate_evaluation_time(
        &self,
        forecast_id: &ForecastId,
        now: DcInstant,
    ) -> Result<(), ForecastRefusal> {
        let anchor_ref = self.anchor.to_anchor_ref()?.to_string();
        let forecast = self.forecasts.get(forecast_id).ok_or_else(|| {
            ForecastRefusal::UnregisteredForecast {
                target: forecast_id.as_str().into(),
                detail: "forecast is absent from the scoring cut".into(),
            }
        })?;
        require_available(now, i128::from(forecast.recorded_upper.as_micros()))?;
        if let Some(witness) = &forecast.witness {
            require_available(now, i128::from(witness.accepted_hi.as_micros()))?;
        }
        let mut pending = vec![(CellId::Forecast, forecast.reg_seq)];
        if let Some(seq) = forecast.witness_seq {
            pending.push((CellId::Forecast, seq));
        }
        if let Some(outcome) = self.forecasts.outcome(forecast_id) {
            pending.push((CellId::Forecast, outcome.fcst_resolution_seq));
            pending.push((CellId::Tape, outcome.tape_resolution_seq));
            if let Some(resolved) = self
                .tape
                .resolutions_for_question(&forecast.record.question)
                .iter()
                .find(|resolution| resolution.seq == outcome.tape_resolution_seq)
            {
                require_available(now, i128::from(resolved.resolution.recorded_at.as_micros()))?;
            }
            if let Some(capture) = self.tape.get_entry(outcome.tape_entry_id) {
                require_available(now, i128::from(capture.entry.captured.as_micros()))?;
                require_available(
                    now,
                    i128::from(capture.entry.release_available_lo.as_micros()),
                )?;
                pending.push((CellId::Tape, capture.seq));
            }
        }
        if let Some(latest) = self.tape.latest_entry(&forecast.record.lane) {
            require_available(now, i128::from(latest.entry.captured.as_micros()))?;
            require_available(
                now,
                i128::from(latest.entry.release_available_lo.as_micros()),
            )?;
            pending.push((CellId::Tape, latest.seq));
        }
        let mut seen = BTreeSet::new();
        while let Some(key @ (cell, seq)) = pending.pop() {
            if !seen.insert(key) {
                continue;
            }
            let time = self.times.get(&key).ok_or_else(|| {
                ForecastRefusal::Ledger(LedgerRefusal::DanglingReference {
                    cell,
                    seq,
                    anchor_ref: anchor_ref.clone(),
                    detail: "scoring evidence clock is absent from the authenticated cut".into(),
                })
            })?;
            require_available(now, time.upper_micros)?;
            pending.extend_from_slice(&time.dependencies);
        }
        Ok(())
    }

    /// Compute the existing per-author/per-lane descriptive proper-loss report
    /// from this cut only. `now` is the requested freshness evaluation time;
    /// advancing it cannot make an old source current. Missing precision, stale
    /// evidence, descriptive registrations and mixed cohorts retain their refusals.
    pub fn score_lane_author(
        &self,
        forecast_ids: &[ForecastId],
        now: DcInstant,
        monitor: StalenessMonitor,
        sink: &mut dyn TraceSink,
    ) -> Result<LaneScoreReport, ForecastRefusal> {
        for id in forecast_ids {
            self.validate_evaluation_time(id, now)?;
        }
        self.forecasts
            .score_lane_author(&self.tape, forecast_ids, now, monitor, sink)
    }
}
