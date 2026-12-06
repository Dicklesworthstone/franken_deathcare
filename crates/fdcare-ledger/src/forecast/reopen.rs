//! Rebuild the writable forecast indexes from authenticated, committed events.
use super::*;
use crate::cas::read_cas_verified;
use crate::ledger::LedgerReader;

fn invalid(seq: u64, detail: &str) -> ForecastRefusal {
    ForecastRefusal::Ledger(LedgerRefusal::DigestMismatch {
        cell: CellId::Forecast,
        detail: format!("invalid forecast history at seq {seq}: {detail}"),
        quarantined: false,
    })
}

fn prior(
    records: &[LedgerRecord],
    seq: u64,
    before: u64,
) -> Result<&LedgerRecord, ForecastRefusal> {
    usize::try_from(seq)
        .ok()
        .filter(|_| seq < before)
        .and_then(|i| records.get(i))
        .filter(|r| r.seq == seq)
        .ok_or_else(|| invalid(before, "dependency is not a prior forecast record"))
}

pub(super) fn registration_upper(recorded: &RecordTime, forecast: &ForecastRecord) -> DcInstant {
    DcInstant::from_micros(
        recorded
            .instant_us
            .saturating_add(i64::try_from(recorded.evidence.offset_bound_us).unwrap_or(i64::MAX))
            .max(forecast.registered_at.as_micros()),
    )
}

impl ForecastRegistry {
    /// Rebuild all indexes at the authenticated CELL-FCST head, including prior
    /// epochs. Only registrations with committed body dependencies become visible.
    /// Linked outcomes additionally require the authenticated tape for this world.
    pub fn open<S: Store>(
        store: &mut S,
        world: WorldKind,
        sink: &mut dyn TraceSink,
    ) -> Result<Self, ForecastRefusal> {
        let records =
            LedgerReader::new(world).read_committed_records(store, CellId::Forecast, sink)?;
        Self::rebuild_records(store, world, &records, None, sink)
    }

    /// Rebuild registrations, witnesses and scored outcomes visible at an authenticated
    /// historical cut. Linked tape outcomes are reconstructed at that same cut, never
    /// from today's tape head. All cells in the anchor must be dependency-closed.
    pub fn open_at_anchor<S: Store>(
        store: &mut S,
        world: WorldKind,
        anchor: &Anchor,
        sink: &mut dyn TraceSink,
    ) -> Result<Self, ForecastRefusal> {
        anchor.encode_canonical(&mut Vec::new())?;
        let reader = LedgerReader::new(world);
        let records = reader.read_at_anchor(store, CellId::Forecast, anchor, sink)?;
        for &(cell, _, _) in &anchor.0 {
            if cell != CellId::Forecast {
                reader.read_at_anchor(store, cell, anchor, sink)?;
            }
        }
        Self::rebuild_records(store, world, &records, Some(anchor), sink)
    }

    fn rebuild_records<S: Store>(
        store: &mut S,
        world: WorldKind,
        records: &[LedgerRecord],
        anchor: Option<&Anchor>,
        sink: &mut dyn TraceSink,
    ) -> Result<Self, ForecastRefusal> {
        let mut registry = Self::new(world);
        let mut tape = None;
        let mut source_assessments = BTreeMap::new();
        for r in records {
            match r.kind {
                RecordKind::Registration => registry.restore_registration(store, records, r)?,
                RecordKind::Witness => {
                    let bytes = read_cas_verified(store, world, CellId::Forecast, r.body)?;
                    if bytes.starts_with(&FMT_WITN_MAGIC) {
                        let (id, witness) = WitnessTimeBound::decode_committed_bytes(&bytes)?;
                        let receipt = registry
                            .forecasts_by_id
                            .get_mut(&id)
                            .ok_or_else(|| invalid(r.seq, "witness cites an unknown forecast"))?;
                        if r.deps != [(CellId::Forecast, receipt.reg_seq)]
                            || receipt.witness.is_some()
                        {
                            return Err(invalid(
                                r.seq,
                                "duplicate witness or wrong registration dependency",
                            ));
                        }
                        receipt.witness = Some(witness);
                        receipt.witness_seq = Some(r.seq);
                    }
                }
                RecordKind::Resolution => {
                    let tape = match &mut tape {
                        Some(t) => t,
                        None => tape.insert(match anchor {
                            Some(anchor) => {
                                TapeRegistry::open_at_anchor(store, world, anchor, sink)?
                            }
                            None => TapeRegistry::open(store, world, sink)?,
                        }),
                    };
                    registry.restore_outcome(store, records, r, tape, &mut source_assessments)?;
                }
                _ => {}
            }
        }
        if let Some(last) = records.last() {
            registry.head = Some((last.seq, last.digest()?));
        }
        Ok(registry)
    }

    fn restore_registration<S: Store>(
        &mut self,
        store: &mut S,
        records: &[LedgerRecord],
        registration: &LedgerRecord,
    ) -> Result<(), ForecastRefusal> {
        let seq = registration.seq;
        let bytes = read_cas_verified(store, self.world, CellId::Forecast, registration.body)?;
        let payload = RegistrationPayload::decode_canonical(&bytes)?;
        let [(CellId::Forecast, body_seq)] = registration.deps.as_slice() else {
            return Err(invalid(
                seq,
                "registration lacks a unique forecast body dependency",
            ));
        };
        let body = prior(records, *body_seq, seq)?;
        if body.kind != RecordKind::ClaimCommit || body.body != payload.prediction_digest {
            return Err(invalid(
                seq,
                "forecast body kind or digest does not match registration",
            ));
        }
        let bytes = read_cas_verified(store, self.world, CellId::Forecast, body.body)?;
        let record = ForecastRecord::decode_canonical(&bytes)?;
        if record.world != self.world {
            return Err(ForecastRefusal::Ledger(LedgerRefusal::CrossWorldMerge {
                target: self.world,
                source: record.world,
            }));
        }
        let forecast_id = record.forecast_id()?;
        if payload.forecast_id != forecast_id.as_str()
            || payload.question_id != record.question.as_str()
            || payload.author_principal != record.author.canonical_label()
            || payload.registered_at_us != record.registered_at.as_micros()
            || payload.availability_cutoff_lo_us != record.cutoff_rule.lower_bound().as_micros()
            || payload.amends_forecast_id.is_some()
            || self.forecasts_by_id.contains_key(&forecast_id)
        {
            return Err(invalid(seq, "conflicting slot or registration fields"));
        }
        self.validate_slot_successor(&record)
            .map_err(|_| invalid(seq, "slot successor replaces the original or changes its context"))?;
        let ql = (record.question.clone(), record.lane.clone());
        if self
            .study_regime
            .get(&ql)
            .is_some_and(|r| *r != record.test_regime)
        {
            return Err(invalid(seq, "mixed study regimes"));
        }
        let recorded_upper = registration_upper(&registration.recorded, &record);
        if matches!(record.purpose, ForecastPurpose::ProspectivePrimary)
            && (recorded_upper >= record.cutoff_rule.lower_bound()
                || record.required_baselines.is_empty()
                || !record.required_baselines.iter().all(|name| {
                    self.registered_baselines
                        .get(&ql)
                        .is_some_and(|set| set.contains(name))
                }))
        {
            return Err(invalid(
                seq,
                "late prospective primary or missing prior baselines",
            ));
        }
        self.index_registration(CommittedForecast {
            content_digest: record.content_digest()?,
            forecast_id,
            body_seq: *body_seq,
            reg_seq: seq,
            reg_record_digest: registration.digest()?,
            witness_seq: None,
            recorded_upper,
            witness: None,
            record,
        });
        Ok(())
    }

    pub(super) fn index_registration(&mut self, receipt: CommittedForecast) {
        let record = &receipt.record;
        let ql = (record.question.clone(), record.lane.clone());
        self.study_regime.insert(ql.clone(), record.test_regime);
        if let ForecastPurpose::Baseline { baseline_name } = &record.purpose {
            self.registered_baselines
                .entry(ql)
                .or_default()
                .insert(baseline_name.clone());
        }
        self.by_qsa
            .entry((
                record.question.clone(),
                record.slot.clone(),
                record.author.clone(),
            ))
            .or_default()
            .push(receipt.forecast_id.clone());
        self.registration_order
            .push((receipt.reg_seq, receipt.forecast_id.clone()));
        self.forecasts_by_id
            .insert(receipt.forecast_id.clone(), receipt);
    }

    fn restore_outcome<S: Store>(
        &mut self,
        store: &mut S,
        records: &[LedgerRecord],
        r: &LedgerRecord,
        tape: &TapeRegistry,
        source_assessments: &mut BTreeMap<u64, crate::source_resolver::SourceAssessment>,
    ) -> Result<(), ForecastRefusal> {
        let bytes = read_cas_verified(store, self.world, CellId::Forecast, r.body)?;
        let payload = ResolutionPayload::decode_canonical(&bytes)?;
        let receipt = payload
            .forecast_id
            .as_deref()
            .and_then(|s| ForecastId::mint(s).ok())
            .and_then(|id| self.get(&id))
            .ok_or_else(|| invalid(r.seq, "resolution cites an unknown registration"))?;
        let (fcst_seq, fcst_digest) = payload
            .resolution_anchor
            .hwm(CellId::Forecast)
            .ok_or_else(|| invalid(r.seq, "missing forecast anchor"))?;
        let (tape_seq, tape_digest) = payload
            .resolution_anchor
            .hwm(CellId::Tape)
            .ok_or_else(|| invalid(r.seq, "missing tape anchor"))?;
        let resolutions = tape.resolutions_for_question(&receipt.record.question);
        let taped = resolutions
            .binary_search_by_key(&tape_seq, |r| r.seq)
            .ok()
            .map(|i| &resolutions[i])
            .ok_or_else(|| invalid(r.seq, "tape resolution not found for question"))?;
        if payload.question_id != receipt.record.question.as_str()
            || payload.availability_cutoff_lo_us
                != receipt.record.cutoff_rule.lower_bound().as_micros()
            || payload.outcome_digest != taped.resolution_digest
            || tape_digest != taped.record_digest
            || tape
                .get_entry(taped.resolution.entry)
                .is_none_or(|capture| capture.entry.lane != receipt.record.lane)
            || fcst_seq < receipt.reg_seq
            || prior(records, fcst_seq, r.seq)?.digest()? != fcst_digest
            || payload.resolution_anchor.0.len() != 2
            || !r.deps.starts_with(&[
                (CellId::Forecast, receipt.reg_seq),
                (CellId::Tape, tape_seq),
            ])
        {
            return Err(invalid(
                r.seq,
                "resolution fields, anchors or dependencies do not match",
            ));
        }
        let observed = match &r.deps[2..] {
            [] => None,
            [(CellId::Forecast, seq)]
                if !matches!(taped.resolution.kind, ResolutionKind::Void(_)) =>
            {
                let observation = prior(records, *seq, r.seq)?;
                if observation.kind != RecordKind::ClaimCommit
                    || observation.deps != r.deps[..2]
                    || fcst_seq < *seq
                {
                    return Err(invalid(
                        r.seq,
                        "scoring observation has mismatched dependencies",
                    ));
                }
                let bytes =
                    read_cas_verified(store, self.world, CellId::Forecast, observation.body)?;
                Some(
                    ForecastObservation::decode_canonical(&bytes)
                        .ok_or_else(|| invalid(r.seq, "invalid scoring observation"))?,
                )
            }
            _ => return Err(invalid(r.seq, "invalid scoring evidence")),
        };
        let source_evidence = tape.source_evidence(tape_seq);
        if matches!(observed, Some(ForecastObservation::NumericMicrounits(_)))
            && source_evidence.is_none()
        {
            return Err(invalid(
                r.seq,
                "numeric observation lacks authenticated source evidence",
            ));
        }
        if let Some((binding, manifest)) = source_evidence {
            let assessment = match source_assessments.entry(tape_seq) {
                std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::btree_map::Entry::Vacant(entry) => entry.insert(
                    crate::source_resolver::reopen_source_assessment(
                        store, self.world, binding, manifest,
                    )
                    .map_err(|_| {
                        invalid(
                            r.seq,
                            "source documents do not verify against the resolution",
                        )
                    })?,
                ),
            };
            assessment.validate_registration(receipt).map_err(|_| {
                invalid(
                    r.seq,
                    "source resolver differs from the registered forecast",
                )
            })?;
            crate::source_resolver::validate_baselines(self, receipt, assessment)
                .map_err(|_| invalid(r.seq, "source resolver differs from the prior baselines"))?;
            if assessment.kind != taped.resolution.kind
                || assessment.observation != observed
                || assessment.outcome != taped.resolution.outcome
                || tape
                    .get_entry(taped.resolution.entry)
                    .is_none_or(|capture| {
                        assessment
                            .tape_entry()
                            .map_or(true, |expected| expected != capture.entry)
                    })
            {
                return Err(invalid(
                    r.seq,
                    "recorded score differs from the captured source observation",
                ));
            }
        }
        let proper_loss_ppm = observed
            .map(|value| value.score(&receipt.record))
            .transpose()?;
        self.check_observation(tape_seq, observed, taped.resolution.kind)?;
        self.index_outcome(
            ForecastOutcomeRecord {
                forecast_id: receipt.forecast_id.clone(),
                tape_resolution_seq: tape_seq,
                fcst_resolution_seq: r.seq,
                tape_entry_id: taped.resolution.entry,
                outcome_claim: taped.resolution.outcome,
                kind: taped.resolution.kind,
                proper_loss_ppm,
            },
            observed,
        );
        Ok(())
    }

    /// Typed realizations of a shared tape resolution must agree across competing
    /// forecasts, including distinct observations with the same numerical loss.
    pub(super) fn check_observation(
        &self,
        seq: u64,
        observation: Option<ForecastObservation>,
        kind: ResolutionKind,
    ) -> Result<(), ForecastRefusal> {
        if !matches!(kind, ResolutionKind::Void(_))
            && self
                .observations
                .get(&seq)
                .is_some_and(|observed| *observed != observation)
        {
            return Err(ForecastRefusal::ScoreOutsideLossSpan {
                field: "source_observation".into(),
                detail: "realized observation differs from the existing tape resolution, or its historical observation was never recorded".into(),
            });
        }
        Ok(())
    }

    pub(super) fn index_outcome(
        &mut self,
        outcome: ForecastOutcomeRecord,
        observation: Option<ForecastObservation>,
    ) {
        let id = &outcome.forecast_id;
        if self
            .outcome(id)
            .is_none_or(|previous| previous.kind != ResolutionKind::First)
        {
            self.outcomes_by_id
                .insert(id.clone(), outcome.tape_resolution_seq);
        }
        self.observations
            .entry(outcome.tape_resolution_seq)
            .or_insert(observation);
        self.applied_resolutions
            .insert((id.clone(), outcome.tape_resolution_seq), outcome);
    }

    pub(super) fn sync_writer<S: Store>(
        &mut self,
        store: &mut S,
        writer: &LedgerWriter,
        sink: &mut dyn TraceSink,
    ) -> Result<(), ForecastRefusal> {
        if writer.cell() != CellId::Forecast || writer.world() != self.world {
            return Err(ForecastRefusal::Ledger(LedgerRefusal::InvalidInput {
                detail: "forecast writer must match registry world and cell".into(),
            }));
        }
        let durable = store.read_committed_head(self.world, CellId::Forecast)?;
        if durable != writer.committed_head()
            || store
                .active_epoch(self.world, CellId::Forecast)?
                .is_some_and(|ep| ep != writer.epoch())
        {
            return Err(ForecastRefusal::Ledger(LedgerRefusal::WriterConflict {
                cell: CellId::Forecast,
                epoch: writer.epoch(),
                detail: "reopen writer at the current forecast head".into(),
            }));
        }
        if self.head != durable.map(|head| (head.seq, head.digest)) {
            *self = Self::open(store, self.world, sink)?;
        }
        Ok(())
    }

    /// Authenticated sequence and digest represented by this forecast view.
    #[must_use]
    pub const fn head(&self) -> Option<(u64, Digest32)> {
        self.head
    }

    /// Registrations in committed sequence order, strictly after the optional cursor.
    pub fn registrations_after(
        &self,
        after: Option<u64>,
    ) -> impl Iterator<Item = &CommittedForecast> {
        let start = after.map_or(0, |seq| {
            self.registration_order.partition_point(|(r, _)| *r <= seq)
        });
        self.registration_order[start..]
            .iter()
            .map(|(_, id)| &self.forecasts_by_id[id])
    }

    /// Frozen original registration occupying this question, slot and author.
    /// Later secondary views never change this answer.
    #[must_use]
    pub fn get_by_slot(
        &self,
        question: &QuestionId,
        slot: &SlotId,
        author: &Principal,
    ) -> Option<&CommittedForecast> {
        self.by_qsa
            .get(&(question.clone(), slot.clone(), author.clone()))
            .and_then(|ids| ids.first())
            .and_then(|id| self.get(id))
    }

    /// The original and every appended view for a slot in committed sequence order.
    /// Each view retains its own identity, assessment and recorded time.
    pub fn registrations_for_slot(
        &self,
        question: &QuestionId,
        slot: &SlotId,
        author: &Principal,
    ) -> impl Iterator<Item = &CommittedForecast> {
        self.by_qsa
            .get(&(question.clone(), slot.clone(), author.clone()))
            .into_iter()
            .flat_map(|ids| ids.iter())
            .map(|id| &self.forecasts_by_id[id])
    }

    /// First-vintage outcome when available, otherwise the latest committed outcome. A historical non-void resolution without a
    /// category has no reproducible loss and is distinct from a void slot.
    #[must_use]
    pub fn outcome(&self, id: &ForecastId) -> Option<&ForecastOutcomeRecord> {
        self.outcomes_by_id
            .get(id)
            .and_then(|seq| self.applied_resolutions.get(&(id.clone(), *seq)))
    }
}
