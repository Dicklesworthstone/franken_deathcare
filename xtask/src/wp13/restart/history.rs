//! Independent predictions and the WP-13 filesystem arm. No laboratory or
//! CLI result can supply a missing prediction or an expected refusal.
use super::expected::Expected;
use super::inputs::{DEFECTS, History, SEED, at, input_id};
use super::*;
use fdcare_ledger::ledger::SequencedCommitReceipt;

pub(super) const MARKER: &str = "2026Q1-65_74-F-TRUST-private";
const TENANT: &str = "operator-custody";

pub(super) struct Trial {
    pub events: History,
    pub prefix: Expected,
    pub settled: Expected,
    pub recovered: Expected,
}

type Mismatches = BTreeMap<&'static str, RegisterCellKind>;

#[derive(PartialEq, Eq)]
pub(super) struct VerifiedCut {
    pub anchor: Anchor,
    pub mismatches: Mismatches,
}

impl Trial {
    pub fn new() -> ResultOf<Self> {
        let events = History::new()?;
        let prefix = Expected::default()
            .next(&events.prefix)
            .map_err(|_| "invalid starting state")?;
        let mut distinct = BTreeSet::from([input_id(&events.settle)]);
        for (defect, code, _) in DEFECTS {
            let proposal = events.change(defect)?;
            if prefix.next(&proposal).err() != Some(code) || !distinct.insert(input_id(&proposal)) {
                return Err(format!("independent refusal prediction failed for {defect}").into());
            }
        }
        // Changed bytes must be independently legal under a new identity.
        let alternative = events.change("conflict")?;
        if prefix.next(&alternative).is_err() || !distinct.insert(input_id(&alternative)) {
            return Err("conflict is not an independent valid proposal".into());
        }
        let settled = prefix
            .next(&events.settle)
            .map_err(|_| "invalid settlement")?;
        let recovered = settled
            .next(&events.recovery)
            .map_err(|_| "invalid recovery")?;
        Ok(Self {
            events,
            prefix,
            settled,
            recovered,
        })
    }

    pub fn expected(&self, n: usize) -> ResultOf<&Expected> {
        match n {
            1 => Ok(&self.prefix),
            2 => Ok(&self.settled),
            3 => Ok(&self.recovered),
            _ => Err("unknown register cut".into()),
        }
    }

    // Challenge the same comparison used on the real replay below. One
    // omitted physical event changes the cut. A different trustee can
    // preserve the summary and the counts, but never the complete state.
    pub fn challenge(
        &self,
        anchor: &Anchor,
        actual: &WorldRegisterProjection,
    ) -> ResultOf<Mismatches> {
        let mut omitted = History::new()?;
        if !matches!(
            omitted.settle.pop(),
            Some(P::Custody(CustodyEvent::InterUnit { .. }))
        ) || self.prefix.next(&omitted.settle).is_ok()
        {
            return Err("accepted an interment with no custody event".into());
        }
        let incomplete = omitted.projected(2)?;
        if self.settled.matches(anchor, &incomplete) {
            return Err("omitted interment escaped independent comparison".into());
        }
        let mut stale = History::new()?;
        for event in &mut stale.prefix {
            if let P::Trust(TrustEvent::EstablishTrust { trustee_role, .. }) = event {
                *trustee_role = RoleId::mint("other_trustee")?;
            }
        }
        let old = stale.projected(2)?;
        if actual.state_digest() != old.state_digest()
            || actual.applied_per_cell != old.applied_per_cell
        {
            return Err("trustee change did not preserve the frozen summary and counts".into());
        }
        let mut mismatches = Mismatches::new();
        for (key, altered, expected) in [
            ("omitted_event_cell", &incomplete, RegisterCellKind::Custody),
            ("stale_summary_cell", &old, RegisterCellKind::Trust),
        ] {
            let found = actual
                .compare_state(altered)
                .err()
                .ok_or_else(|| format!("full comparison missed {key}"))?;
            if found != expected {
                return Err(format!("wrong register identified for {key}").into());
            }
            mismatches.insert(key, found);
        }
        Ok(mismatches)
    }
}

pub(super) fn op(n: u64) -> OperationId {
    OperationId::from_seed_and_step(SEED, n)
}

pub(super) struct Control<'a> {
    pub path: PathBuf,
    pub trial: &'a Trial,
}

fn engine() -> ResultOf<RegisterLedgerEngine> {
    Ok(RegisterLedgerEngine::new(
        WorldKind::Sim,
        TenantId::mint(TENANT)?,
        1,
    ))
}

fn recorded(hour: i64) -> RecordTime {
    sim_record_time(at(hour).as_micros())
}

impl Control<'_> {
    fn open(&self) -> ResultOf<Wp13FsStore> {
        let mut store = Wp13FsStore::open(self.path.clone(), &derive_key_seed(SEED))?;
        let selector = fdcare_world::binding::WorldSelector::parse(crate::m0_reads_custody::WORLD)?;
        store.partition = Some((selector.world().clone(), TenantId::mint(TENANT)?));
        Ok(store)
    }

    pub fn check(&self, n: usize) -> ResultOf<VerifiedCut> {
        let mut store = self.open()?;
        let reader = engine()?;
        let mut sink = NoopTraceSink;
        reader.verify_all_cells(&mut store, &mut sink)?;
        let anchor = reader.snapshot_anchor(&mut store, &mut sink)?;
        let (result, view) = reader.verify_bit_identical_replay(&mut store, &anchor, &mut sink)?;
        let expected = self.trial.expected(n)?;
        if view.high_water_mark.to_anchor_ref()? != anchor.to_anchor_ref()?
            || result.replayed_records != expected.records()
            || !expected.matches(&anchor, &view.state)
        {
            return Err(format!("WP-13 replay disagrees with independent cut {n}").into());
        }
        view.state
            .compare_state(&self.trial.events.projected(n)?)
            .map_err(|cell| format!("WP-13 state differs in {}", cell.canonical_id()))?;
        let mismatches = if n == 2 {
            self.trial.challenge(&anchor, &view.state)?
        } else {
            Mismatches::new()
        };
        Ok(VerifiedCut { anchor, mismatches })
    }

    pub fn commit(&self, n: usize) -> ResultOf<VerifiedCut> {
        let h = &self.trial.events;
        let (events, hour) = match n {
            1 if !self.path.exists() => (&h.prefix, 4),
            2 => (&h.settle, 8),
            3 => (&h.recovery, 25),
            _ => return Err("invalid restart operation or reused directory".into()),
        };
        let receipt = engine()?.commit_batch(
            &mut self.open()?,
            op(u64::try_from(n)?),
            events,
            recorded(hour),
            &mut NoopTraceSink,
        )?;
        let cut = self.check(n)?;
        if receipt.published_records.len() != events.len()
            || receipt.journal_entry.seq + 1 != u64::try_from(n)?
            || cut.anchor.hwm(CellId::OperationJournal)
                != Some((receipt.journal_entry.seq, receipt.opj_record.digest))
        {
            return Err("wrong WP-13 receipt after cold reopen".into());
        }
        Ok(cut)
    }

    pub fn refuse(&self, name: &str) -> ResultOf<(u16, u8)> {
        let before = self.check(1)?;
        let files = cohort_store_files(&self.path, MARKER)?;
        let proposal = self.trial.events.change(name)?;
        let Err(err) = engine()?.commit_batch(
            &mut self.open()?,
            op(2),
            &proposal,
            recorded(8),
            &mut NoopTraceSink,
        ) else {
            return Err(format!("expected WP-13 refusal for {name}").into());
        };
        match (&err, name) {
            (
                RegisterLedgerError::Ledger(LedgerRefusal::CohortKeyPiiField { at: None }),
                "cohort",
            ) => {}
            (RegisterLedgerError::Domain(_), name) if name != "cohort" => {}
            _ => {
                return Err(
                    format!("wrong WP-13 refusal layer for {name} (code {})", err.code()).into(),
                );
            }
        }
        if err.to_string().contains(MARKER) {
            return Err("WP-13 refusal echoed the rejected cohort".into());
        }
        if before != self.check(1)? || files != cohort_store_files(&self.path, MARKER)? {
            return Err("WP-13 refusal changed a committed file or a control case".into());
        }
        Ok((err.code(), err.exit_code()))
    }

    pub fn retry(&self, n: usize) -> ResultOf<SequencedCommitReceipt> {
        let before = self.check(n)?;
        let files = cohort_store_files(&self.path, MARKER)?;
        let events = &self.trial.events;
        if n == 3 {
            let independent = engine()?.commit_batch(
                &mut self.open()?,
                op(3),
                &events.recovery,
                recorded(25),
                &mut NoopTraceSink,
            )?;
            if independent.journal_entry.op != op(3)
                || before.anchor.hwm(CellId::OperationJournal)
                    != Some((2, independent.opj_record.digest))
                || independent.published_records.len() != events.recovery.len()
                || independent.closed_anchor.hwm(CellId::Custody)
                    != before.anchor.hwm(CellId::Custody)
            {
                return Err("independent WP-13 retry did not resolve the physical recovery".into());
            }
        }
        let receipt = engine()?.commit_batch(
            &mut self.open()?,
            op(2),
            &events.settle,
            recorded(8),
            &mut NoopTraceSink,
        )?;
        let Err(RegisterLedgerError::Ledger(conflict)) = engine()?.commit_batch(
            &mut self.open()?,
            op(2),
            &events.change("conflict")?,
            recorded(8),
            &mut NoopTraceSink,
        ) else {
            return Err("different transaction reused the WP-13 identity".into());
        };
        let (_, original) = engine()?.verify_bit_identical_replay(
            &mut self.open()?,
            &receipt.closed_anchor,
            &mut NoopTraceSink,
        )?;
        if (conflict.code(), conflict.exit_code()) != (231, 6)
            || before != self.check(n)?
            || files != cohort_store_files(&self.path, MARKER)?
            || receipt.journal_entry.op != op(2)
            || receipt.journal_entry.seq != 1
            || receipt.published_records.len() != events.settle.len()
            || original.state != events.projected(2)?
            || !self
                .trial
                .settled
                .matches(&receipt.closed_anchor, &original.state)
        {
            return Err("WP-13 retry or conflict changed a settled result".into());
        }
        Ok(receipt)
    }
}
