//! A deliberately small accounting model for this script only. No projection,
//! ledger reader or register transition participates in predicting a decision.

use super::inputs::{ACCOUNT, COHORT, CONTRACT, RIGHT, SITE, at, case, grave};
use super::*;
use fdcare_world::registers::{ContractStatusTag, TrustPosting, TrustPostingKind};

#[derive(Debug, Clone, Eq, PartialEq)]
enum Position {
    Held(RoleId, CustodyLocation),
    Offered(OccurrenceId, RoleId, DcInstant),
    Missing(DiscrepancyId, RoleId),
    Buried(SpaceId),
}

#[derive(Debug, Clone, Eq, PartialEq)]
struct Unit {
    owner: ProviderCaseId,
    position: Position,
    since: DcInstant,
    ambient: Option<DcInstant>,
    scan: Option<DcInstant>,
    tag: TagDigest,
    missed: Option<(DcInstant, DcInstant, DcInstant)>,
}

impl Unit {
    fn deadline(&self, hours: u32) -> Option<DcInstant> {
        self.ambient.map(|start| {
            DcInstant::from_micros(start.as_micros() + i64::from(hours) * MICROS_PER_HOUR)
        })
    }

    fn check(&self, seen: &ProjectedRemainsUnit) -> bool {
        let position = match (&self.position, &seen.custody) {
            (
                Position::Held(who, place),
                CustodyState::InCustody {
                    holder,
                    location,
                    ambient_since,
                },
            ) => (who, place, &self.ambient) == (holder, location, ambient_since),
            (Position::Buried(expected), CustodyState::Interred { space }) => expected == space,
            _ => false,
        };
        position
            && self.owner == seen.provider_case
            && self.since == seen.custody_since
            && self.scan.is_some() == seen.stage2_verified
            && self.tag == seen.tag
            && self.missed
                == seen
                    .holding_breach
                    .map(|b| (b.started_at, b.due_at, b.observed_at))
    }
}

// Ledger order tells us which receipts have been observed. Their effective
// times determine how much of that money can back a particular posting.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
struct Receipts {
    entries: Vec<(DcInstant, i128)>,
    total: i128,
}

impl Receipts {
    fn record(&mut self, when: DcInstant, amount: i128) -> Result<(), u16> {
        self.total = self.total.checked_add(amount).ok_or(140u16)?;
        self.entries.push((when, amount));
        Ok(())
    }

    fn through(&self, when: DcInstant) -> Option<i128> {
        self.entries
            .iter()
            .filter(|(t, _)| *t <= when)
            .try_fold(0i128, |sum, (_, amount)| sum.checked_add(*amount))
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub(super) struct Expected {
    heads: BTreeMap<CellId, u64>,
    cases: BTreeMap<ProviderCaseId, CaseEpisodeStatus>,
    units: BTreeMap<RemainsUnitId, Unit>,
    legs: BTreeSet<CustodyLegId>,
    bays: u32,
    developed: Option<DcInstant>,
    saleable: Option<DcInstant>,
    established: Option<DcInstant>,
    executed: Option<(DcInstant, i128)>,
    funded: Option<DcInstant>,
    right: Option<(RightId, ContractId, DcInstant)>,
    slot: Option<(RemainsUnitId, SpaceId, DcInstant, Digest32)>,
    performed: Option<(ProviderCaseId, OccurrenceId, DcInstant, Digest32)>,
    matched: Option<(ProviderCaseId, DcInstant)>,
    payments: Receipts,
    pub principal: i128,
    income: i128,
    draws: i128,
    postings: BTreeMap<DcInstant, Vec<TrustPosting>>,
}

impl Expected {
    pub fn available(&self) -> i128 {
        self.income - self.draws
    }

    fn post(&mut self, at: DcInstant, kind: TrustPostingKind, minor: i128) {
        self.postings
            .entry(at)
            .or_default()
            .push(TrustPosting { at, kind, minor });
    }

    // Sweep the proposed history in effective time. A new draw must leave
    // enough for every draw it affects, including ones recorded before it.
    // Receipts effective at a draw's own instant count if already observed.
    fn check_draws_from(&self, start: DcInstant) -> Result<(), u16> {
        let mut held = 0i128;
        for (&when, group) in &self.postings {
            let mut drawn = false;
            for p in group {
                held = match p.kind {
                    TrustPostingKind::Principal => continue,
                    TrustPostingKind::Income => held.checked_add(p.minor),
                    TrustPostingKind::Debit => {
                        drawn = true;
                        held.checked_sub(p.minor)
                    }
                }
                .ok_or(142u16)?;
            }
            if when >= start && drawn && held < 0 {
                return Err(142);
            }
        }
        Ok(())
    }

    pub fn refrigerated(&self) -> usize {
        self.units
            .values()
            .filter(|u| matches!(&u.position, Position::Held(_, loc) if loc.refrigerated))
            .count()
    }

    pub fn records(&self) -> u64 {
        self.heads.values().sum()
    }

    pub fn next(&self, events: &[P]) -> Result<Self, u16> {
        if events.is_empty() {
            return Err(120);
        }
        let mut next = self.clone();
        let operation = next.heads.entry(CellId::OperationJournal).or_default();
        *operation += 1;
        // The two writers independently use these fixed Sim recording times.
        let recorded = match *operation {
            1 => at(4),
            2 => at(8),
            3 => at(25),
            _ => return Err(120),
        };
        for event in events {
            let cell = match event {
                P::Case(_) => CellId::Case,
                P::Space(_) => CellId::Space,
                P::Contract(_) => CellId::Contract,
                P::Trust(_) => CellId::Trust,
                P::Custody(_) => CellId::Custody,
            };
            *next.heads.entry(cell).or_default() += 1;
            next.observe(event, recorded)?;
        }
        let buried = next
            .units
            .iter()
            .filter_map(|(id, u)| match u.position {
                Position::Buried(space) => Some((*id, space, u.since)),
                _ => None,
            })
            .collect::<Vec<_>>();
        if buried
            != next
                .slot
                .map(|(id, space, t, _)| (id, space, t))
                .into_iter()
                .collect::<Vec<_>>()
            || next.units.len() != next.cases.len()
            || !next
                .units
                .values()
                .map(|u| u.owner)
                .collect::<BTreeSet<_>>()
                .iter()
                .eq(next.cases.keys())
            || next.refrigerated() > next.bays as usize
            || next.available() < 0
            || next.funded.is_some() != next.slot.is_some()
            || next.matched.is_some() != next.slot.is_some()
            || next
                .units
                .values()
                .any(|u| matches!(u.position, Position::Offered(..) | Position::Missing(..)))
        {
            return Err(120);
        }
        Ok(next)
    }

    fn observe(&mut self, event: &P, recorded: DcInstant) -> Result<(), u16> {
        match event {
            P::Case(CaseEvent::OpenEpisode { provider_case, .. }) => {
                if self
                    .cases
                    .insert(*provider_case, CaseEpisodeStatus::Open)
                    .is_some()
                {
                    return Err(120);
                }
            }
            P::Case(CaseEvent::UpdateStatus {
                provider_case,
                status,
                ..
            }) => *self.cases.get_mut(provider_case).ok_or(120u16)? = *status,
            P::Space(SpaceEvent::DevelopSpace {
                space,
                capacity: 1,
                at,
                ..
            }) if *space == grave() && self.developed.is_none() => self.developed = Some(*at),
            P::Space(SpaceEvent::DesignateSaleable { space, at, .. })
                if *space == grave() && self.developed.is_some_and(|t| t <= *at) =>
            {
                self.saleable = Some(*at)
            }
            P::Custody(CustodyEvent::RegisterCoolerCapacity {
                site, rated_bays, ..
            }) if *site == SiteId::mint(SITE) => self.bays = *rated_bays,
            P::Space(SpaceEvent::IssueRight {
                space,
                right,
                contract: Some(contract),
                at,
                slots: 1,
                ..
            }) if *space == grave()
                && self.saleable.is_some_and(|t| t <= *at)
                && self.right.is_none() =>
            {
                self.right = Some((*right, *contract, *at))
            }
            P::Space(SpaceEvent::RecordInterment {
                unit,
                space,
                at,
                right,
                release_act_ref,
                provider_case,
                stage2_tag,
                slot_index: 0,
                ..
            }) => {
                if !self
                    .right
                    .is_some_and(|(id, _, t)| id == *right && t <= *at)
                    || self.slot.is_some()
                    || *space != grave()
                    || !self
                        .units
                        .get(unit)
                        .is_some_and(|u| u.owner == *provider_case && u.tag == *stage2_tag)
                {
                    return Err(120);
                }
                self.slot = Some((*unit, *space, *at, *release_act_ref));
            }
            P::Contract(ContractEvent::ExecuteContract {
                cohort,
                contract,
                contract_total,
                at,
                ..
            }) if *contract == ContractId::mint(CONTRACT) && self.executed.is_none() => {
                if cohort.as_str() != COHORT {
                    return Err(175);
                }
                self.executed = Some((*at, contract_total.mantissa()));
            }
            P::Contract(ContractEvent::RecordPayment {
                contract,
                amount,
                at,
                ..
            }) if *contract == ContractId::mint(CONTRACT)
                && self.executed.is_some_and(|(t, _)| t <= *at) =>
            {
                if *at > recorded {
                    return Err(140);
                }
                self.payments.record(*at, amount.mantissa())?;
            }
            P::Contract(ContractEvent::ObserveSimMaturity(e))
                if e.contract == ContractId::mint(CONTRACT)
                    && self.cases.contains_key(&e.provider_case)
                    && self.executed.is_some_and(|(t, _)| t <= e.performed_at) =>
            {
                self.performed = Some((e.provider_case, e.occurrence, e.performed_at, e.act_ref))
            }
            P::Contract(ContractEvent::RecordMaturityMatch {
                contract,
                provider_case,
                occurrence,
                at,
                attested_act_ref,
                ..
            }) => {
                if *contract != ContractId::mint(CONTRACT)
                    || !self.performed.is_some_and(|(id, op, t, act)| {
                        (id, op, Some(act)) == (*provider_case, *occurrence, *attested_act_ref)
                            && t <= *at
                    })
                {
                    return Err(179);
                }
                self.matched = Some((*provider_case, *at));
            }
            P::Trust(TrustEvent::EstablishTrust {
                trust,
                kind: TrustKindTag::PerpetualCare,
                site,
                at,
                ..
            }) if *trust == TrustId::mint(ACCOUNT)
                && *site == SiteId::mint(SITE)
                && self.established.is_none() =>
            {
                self.established = Some(*at)
            }
            P::Trust(TrustEvent::RecordDeposit {
                trust,
                source_contract,
                source_right,
                at,
                amount,
                ..
            }) => {
                let Some((start, total)) = self.executed else {
                    return Err(140);
                };
                if *trust != TrustId::mint(ACCOUNT)
                    || self.established.is_none_or(|t| t > *at)
                    || *at > recorded
                    || self.payments.total != total
                    || self.payments.through(*at) != Some(total)
                    || amount.mantissa() > total
                    || self.funded.is_some()
                    || !self.right.is_some_and(|(r, c, t)| {
                        (Some(r), Some(c)) == (*source_right, *source_contract)
                            && start <= t
                            && t <= *at
                    })
                {
                    return Err(140);
                }
                self.principal = amount.mantissa();
                self.principal.checked_add(self.available()).ok_or(140u16)?;
                self.funded = Some(*at);
                self.post(*at, TrustPostingKind::Principal, self.principal);
            }
            P::Trust(TrustEvent::RecordIncomeOrGain {
                trust,
                signed_amount,
                at,
                ..
            }) if *trust == TrustId::mint(ACCOUNT)
                && self.established.is_some_and(|t| t <= *at) =>
            {
                if *at > recorded {
                    return Err(140);
                }
                let gain = signed_amount.mantissa();
                self.income = self.income.checked_add(gain).ok_or(140u16)?;
                self.income
                    .checked_sub(self.draws)
                    .and_then(|net| self.principal.checked_add(net))
                    .ok_or(140u16)?;
                self.post(*at, TrustPostingKind::Income, gain);
            }
            P::Trust(TrustEvent::RecordDistribution {
                trust, amount, at, ..
            }) => {
                let charged = self.draws.checked_add(amount.mantissa()).ok_or(142u16)?;
                if *trust != TrustId::mint(ACCOUNT)
                    || *at > recorded
                    || self.funded.is_none_or(|t| t > *at)
                    || charged > self.income
                {
                    return Err(142);
                }
                self.draws = charged;
                self.post(*at, TrustPostingKind::Debit, amount.mantissa());
                self.check_draws_from(*at)?;
            }
            P::Custody(CustodyEvent::IntakeUnit {
                unit,
                provider_case,
                holder,
                location,
                tag,
                at,
                ..
            }) => {
                let record = Unit {
                    owner: *provider_case,
                    position: Position::Held(holder.clone(), *location),
                    since: *at,
                    ambient: (!location.refrigerated).then_some(*at),
                    scan: None,
                    tag: *tag,
                    missed: None,
                };
                if !self.cases.contains_key(provider_case)
                    || self.units.insert(*unit, record).is_some()
                {
                    return Err(120);
                }
            }
            P::Custody(custody) => self.move_unit(custody)?,
            _ => return Err(120),
        }
        Ok(())
    }

    fn move_unit(&mut self, event: &CustodyEvent) -> Result<(), u16> {
        use CustodyEvent::*;
        let (&id, &t) = match event {
            RecordGiveLeg { unit, at, .. }
            | RecordReceiveLeg { unit, at, .. }
            | MoveStorage { unit, at, .. }
            | RecordStage2Identity { unit, at, .. }
            | InterUnit { unit, at, .. }
            | OpenDiscrepancy { unit, at, .. }
            | CloseDiscrepancy { unit, at, .. } => (unit, at),
            _ => return Err(120),
        };
        let unit = self.units.get_mut(&id).ok_or(120u16)?;
        if t < unit.since {
            return Err(120);
        }
        unit.position = match (event, &unit.position) {
            (
                RecordGiveLeg {
                    leg_id,
                    tag,
                    occurrence,
                    from_holder,
                    to_holder,
                    from_location,
                    countersign_by,
                    ..
                },
                Position::Held(holder, loc),
            ) if holder == from_holder
                && loc == from_location
                && t < *countersign_by
                && *tag == unit.tag
                && self.legs.insert(*leg_id) =>
            {
                Position::Offered(*occurrence, to_holder.clone(), *countersign_by)
            }
            (
                RecordReceiveLeg {
                    leg_id,
                    tag,
                    occurrence,
                    receiver_holder,
                    to_location,
                    ..
                },
                Position::Offered(op, to, by),
            ) if (occurrence, receiver_holder) == (op, to)
                && t <= *by
                && *tag == unit.tag
                && self.legs.insert(*leg_id) =>
            {
                Position::Held(to.clone(), *to_location)
            }
            (
                MoveStorage {
                    tag,
                    holder,
                    to_location,
                    holding_limit_hours,
                    ..
                },
                Position::Held(current, _),
            ) if holder == current && *tag == unit.tag => {
                if unit
                    .deadline(*holding_limit_hours)
                    .is_some_and(|due| t > due)
                {
                    return Err(122);
                }
                if to_location.refrigerated {
                    unit.ambient = None;
                }
                Position::Held(holder.clone(), *to_location)
            }
            (RecordStage2Identity { tag, .. }, Position::Held(..)) if *tag == unit.tag => {
                unit.scan = Some(t);
                return Ok(());
            }
            (
                InterUnit {
                    space,
                    tag,
                    release_act_ref,
                    ..
                },
                Position::Held(..),
            ) if unit.scan.is_some_and(|scan| scan <= t)
                && *tag == unit.tag
                && self.slot == Some((id, *space, t, *release_act_ref)) =>
            {
                Position::Buried(*space)
            }
            (
                OpenDiscrepancy {
                    discrepancy_id,
                    kind: DiscrepancyKind::RestoreGap,
                    ..
                },
                Position::Held(holder, _),
            ) => Position::Missing(*discrepancy_id, holder.clone()),
            (
                CloseDiscrepancy {
                    discrepancy_id,
                    restored_holder: None,
                    restored_location: Some(place),
                    ..
                },
                Position::Missing(gap, holder),
            ) if gap == discrepancy_id => {
                if let Some((start, due)) = unit.ambient.zip(unit.deadline(24))
                    && t > due
                {
                    unit.missed = Some((start, due, t));
                }
                if place.refrigerated {
                    unit.ambient = None;
                }
                Position::Held(holder.clone(), *place)
            }
            _ => return Err(120),
        };
        unit.since = t;
        Ok(())
    }

    fn heads_match(&self, actual: &Anchor) -> bool {
        actual.0.len() == self.heads.len()
            && self.heads.iter().all(|(&cell, &count)| {
                actual.hwm(cell).and_then(|(seq, _)| seq.checked_add(1)) == Some(count)
            })
    }

    pub fn matches(&self, actual: &Anchor, state: &WorldRegisterProjection) -> bool {
        let Some(trust) = state.trusts.get(&TrustId::mint(ACCOUNT)) else {
            return false;
        };
        let Some(space) = state.spaces.get(&grave()) else {
            return false;
        };
        let control = case(2);
        self.heads_match(actual)
            && self.units.len() == state.units.len()
            && self
                .units
                .iter()
                .all(|(id, unit)| state.units.get(id).is_some_and(|seen| unit.check(seen)))
            && self.cases.len() == state.cases.len()
            && self.cases.iter().all(|(id, status)| {
                state
                    .cases
                    .get(id)
                    .is_some_and(|seen| seen.status == *status)
            })
            && state
                .cases
                .get(&control)
                .is_some_and(|c| c.opened_at == at(0) && c.status == CaseEpisodeStatus::Open)
            && self.legs.iter().eq(state.custody_legs.keys())
            && state.cooler_capacity.get(&SiteId::mint(SITE)) == Some(&self.bays)
            && state.trusts.len() == 1
            && state.spaces.len() == 1
            && self.established == Some(trust.established_at)
            && self.funded
                == trust
                    .latest_right_deposit
                    .get(&RightId::mint(RIGHT))
                    .copied()
            && self.funded
                == trust
                    .latest_contract_deposit
                    .get(&ContractId::mint(CONTRACT))
                    .copied()
            && self.refrigerated() == state.refrigerated_occupancy(SiteId::mint(SITE)) as usize
            && self.principal == trust.principal_minor
            && self.income == trust.income_minor
            && self.draws == trust.distributions_minor
            && self.postings.values().flatten().eq(&trust.postings)
            && Some(self.principal + self.available()) == trust.checked_balance_minor()
            && Some(self.available()) == trust.checked_spendable_minor()
            && space.saleable == self.saleable.is_some()
            && space.capacity == 1
            && space.occupied_slots.len() == usize::from(self.slot.is_some())
            && space.occupied_slots.get(&0).map(|v| v.0) == self.slot.map(|v| v.0)
            && state.rights.len() == usize::from(self.right.is_some())
            && state
                .rights
                .get(&RightId::mint(RIGHT))
                .map(|r| (r.right, r.contract, r.issued_at, r.used_slots))
                == self
                    .right
                    .map(|(r, c, t)| (r, Some(c), t, u8::from(self.slot.is_some())))
            && state.contracts.len() == usize::from(self.matched.is_some())
            && state.contracts.get(&ContractId::mint(CONTRACT)).map(|c| {
                (
                    c.matched_case,
                    c.matched_at,
                    c.status,
                    c.payments_minor_total,
                )
            }) == self.matched.map(|(id, t)| {
                (
                    Some(id),
                    Some(t),
                    ContractStatusTag::Matured,
                    self.payments.total,
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wp13::restart::history::{Control, Trial};
    use crate::wp13::restart::inputs::{DEFECTS, History, input_id};

    #[test]
    fn conservation_through_two_handoffs_an_interment_and_a_late_recovery() {
        let t = Trial::new().unwrap();
        let control = RemainsUnitId::mint(102);
        for (cut, records, bays, principal, income) in [
            (&t.prefix, 16, 1, 0, 4_000),
            (&t.settled, 29, 1, 125_000, 1_500),
            (&t.recovered, 32, 2, 125_000, 1_500),
        ] {
            assert_eq!(cut.units.len(), 3);
            assert_eq!(cut.cases.len(), 3);
            assert_eq!(cut.legs.len(), 4);
            assert_eq!(cut.records(), records);
            assert_eq!(cut.refrigerated(), bays);
            assert_eq!((cut.principal, cut.available()), (principal, income));
            assert_eq!(cut.income, cut.available() + cut.draws);
            assert_eq!(cut.units[&control], t.prefix.units[&control]);
        }
        let provider = RemainsUnitId::mint(101);
        let late = RemainsUnitId::mint(103);
        assert_eq!(t.prefix.units[&provider].since, at(4));
        assert_eq!(t.prefix.units[&provider].deadline(24), Some(at(24)));
        assert_eq!(
            t.settled.units[&provider].position,
            Position::Buried(grave())
        );
        assert_eq!(t.settled.units[&provider].scan, Some(at(6)));
        assert_eq!(t.settled.payments.total, 500_000);
        assert_eq!(t.settled.principal + t.settled.available(), 126_500);
        assert_eq!(
            t.recovered.units[&late].missed,
            Some((at(0), at(24), at(25)))
        );
        assert_eq!(t.recovered.units[&late].ambient, None);
    }

    #[test]
    fn single_defects_refuse_at_the_expected_boundary_without_spending_the_prefix() {
        let events = History::new().unwrap();
        let start = Expected::default().next(&events.prefix).unwrap();
        let original = start.clone();
        let mut digests = BTreeSet::from([input_id(&events.settle)]);
        for ((name, code, exit), pair) in
            DEFECTS
                .into_iter()
                .zip([(120, 3), (122, 3), (175, 7), (179, 3), (140, 3), (142, 3)])
        {
            let bad = events.change(name).unwrap();
            assert!(digests.insert(input_id(&bad)));
            assert_eq!((code, exit), pair);
            assert_eq!(start.next(&bad), Err(code), "{name}");
            assert_eq!(start, original);
        }
        assert!(events.change("unlisted").is_err());
        assert_eq!(start.next(&events.settle).unwrap().available(), 1_500);
        assert_eq!(
            start
                .next(&events.change("conflict").unwrap())
                .unwrap()
                .principal,
            125_001
        );
    }

    #[test]
    fn omission_duplicate_and_out_of_order_effective_times_cannot_balance() {
        let t = Trial::new().unwrap();
        let mut prefix = t.events.prefix.clone();
        prefix.push(prefix[8].clone());
        assert!(Expected::default().next(&prefix).is_err());
        assert!(Expected::default().next(&t.events.prefix[..14]).is_err());
        let mut independent = t.events.settle.clone();
        for event in &mut independent {
            if let P::Custody(CustodyEvent::RecordStage2Identity { at: when, .. }) = event {
                *when = at(8);
            }
        }
        assert!(t.prefix.next(&independent).is_err());
        let mut early = t.events.settle.clone();
        for event in &mut early {
            if let P::Trust(TrustEvent::RecordDeposit { at: when, .. }) = event {
                *when = at(2);
            }
        }
        assert_eq!(t.prefix.next(&early), Err(140));
        let mut timely = t.events.recovery.clone();
        if let P::Custody(CustodyEvent::CloseDiscrepancy { at: when, .. }) = &mut timely[1] {
            *when = at(24);
        }
        let at_limit = t.settled.next(&timely).unwrap();
        assert!(at_limit.units.values().all(|u| u.missed.is_none()));
    }

    #[test]
    fn the_prediction_counts_only_income_effective_by_the_draw() {
        let mut events = History::new().unwrap();
        let mut later = events.prefix.clone();
        for event in &mut later {
            if let P::Trust(TrustEvent::RecordIncomeOrGain { at: when, .. }) = event {
                *when = at(8);
            }
        }
        // The first operation is recorded at hour 4.
        assert_eq!(Expected::default().next(&later), Err(140));
        for event in &mut events.prefix {
            if let P::Trust(TrustEvent::RecordIncomeOrGain { signed_amount, .. }) = event {
                *signed_amount = Money::from_minor(FaUnitRef::usd(), 2_499);
            }
        }
        let prefix = Expected::default().next(&events.prefix).unwrap();
        assert_eq!(prefix.available(), 2_499);
        // The second receipt always appears before the draw in the input and
        // within the hour-8 recording cut. Move only its effective instant.
        let settle = |when| {
            let mut proposals = events.settle.clone();
            let index = proposals
                .iter()
                .position(|e| matches!(e, P::Trust(TrustEvent::RecordDistribution { .. })))
                .unwrap();
            proposals.insert(
                index,
                P::Trust(TrustEvent::RecordIncomeOrGain {
                    trust: TrustId::mint(ACCOUNT),
                    signed_amount: Money::from_minor(FaUnitRef::usd(), 1_501),
                    flow_source_digest: Digest32::blake3(b"second Sim receipt"),
                    at: when,
                }),
            );
            prefix.next(&proposals)
        };
        let draw = at(7).as_micros();
        for instant in [draw - 1, draw] {
            let settled = settle(DcInstant::from_micros(instant)).unwrap();
            assert_eq!(
                (settled.income, settled.draws, settled.available()),
                (4_000, 2_500, 1_500)
            );
        }
        assert_eq!(settle(DcInstant::from_micros(draw + 1)), Err(142));
        assert_eq!((prefix.records(), prefix.available()), (16, 2_499));
    }

    #[test]
    fn a_backdated_draw_preserves_every_later_draw_at_its_own_instant() {
        // The original 4,000 pays 2,500 at hour 7. We then learn of a
        // receipt near hour 7 and a second distribution effective at hour 6.
        // A gain one microsecond late leaves just 1,500 free at hour 7.
        // A later loss leaves hour 7 unchanged but limits the total draw.
        // (microseconds from hour 7, signed posting, left at hour 7, total left)
        for (offset, gain, at_seven, total) in [
            (-1, 1_500, 3_000, 3_000),
            (0, 1_500, 3_000, 3_000),
            (1, 1_500, 1_500, 3_000),
            (1, -1_499, 1_500, 1),
            (1, -1_500, 1_500, 0),
        ] {
            let mut events = History::new().unwrap();
            events.settle.push(P::Trust(TrustEvent::RecordIncomeOrGain {
                trust: TrustId::mint(ACCOUNT),
                signed_amount: Money::from_minor(FaUnitRef::usd(), gain),
                flow_source_digest: Digest32::blake3(b"Sim income near the original draw"),
                at: DcInstant::from_micros(at(7).as_micros() + offset),
            }));
            let prefix = Expected::default().next(&events.prefix).unwrap();
            let settled = prefix.next(&events.settle).unwrap();
            assert_eq!(settled.available(), total);
            for minor in [1, 2, 1_500, 1_501, 3_000, 3_001] {
                let draw = P::Trust(TrustEvent::RecordDistribution {
                    trust: TrustId::mint(ACCOUNT),
                    amount: PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), minor)).unwrap(),
                    act_ref: Digest32::blake3(b"Sim backdated distribution"),
                    at: at(6),
                });
                let prediction = settled.next(std::slice::from_ref(&draw));
                let mut state = events.projected(2).unwrap();
                let before = state.clone();
                let observed = state.apply_payload(&draw, &mut NoopRegisterTraceSink);
                if minor > at_seven || minor > total {
                    assert_eq!(prediction, Err(142));
                    assert_eq!(observed.unwrap_err().code(), 142);
                    assert_eq!(state, before);
                } else {
                    let expected = prediction.unwrap();
                    observed.unwrap();
                    let account = &state.trusts[&TrustId::mint(ACCOUNT)];
                    assert_eq!(expected.principal, 125_000);
                    assert_eq!(expected.available(), total - minor);
                    assert_eq!(account.checked_spendable_at(at(6)), Some(4_000 - minor));
                    assert_eq!(account.checked_spendable_at(at(7)), Some(at_seven - minor));
                    assert_eq!(
                        account.checked_spendable_minor(),
                        Some(expected.available())
                    );
                    assert!(expected.postings.values().flatten().eq(&account.postings));
                }
            }
        }
    }

    #[test]
    fn the_prediction_requires_payment_by_the_credit_and_postings_by_registration() {
        let trial = Trial::new().unwrap();
        let settle = |paid, drawn| {
            let mut events = trial.events.settle.clone();
            for e in &mut events {
                match e {
                    P::Contract(ContractEvent::RecordPayment { at, .. }) => *at = paid,
                    P::Trust(TrustEvent::RecordDistribution { at, .. }) => *at = drawn,
                    _ => {}
                }
            }
            trial.prefix.next(&events)
        };
        let credit = at(6);
        let after = DcInstant::from_micros(credit.as_micros() + 1);
        assert_eq!(settle(after, at(7)), Err(140));
        assert_eq!(settle(credit, at(9)), Err(142));
        let exact = settle(credit, at(8)).unwrap();
        assert_eq!((exact.principal, exact.available()), (125_000, 1_500));
        assert_eq!(
            trial.prefix.next(&trial.events.settle).unwrap(),
            trial.settled
        );
    }

    #[test]
    fn real_heads_and_full_state_detect_missing_history_and_summary_collisions() {
        let trial = Trial::new().unwrap();
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/test-tmp")
            .join(format!(
                "wp13-restart-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        let store = Control {
            path,
            trial: &trial,
        };
        let prefix = store.commit(1).unwrap();
        assert!(prefix.mismatches.is_empty());
        let prefix = prefix.anchor;
        assert!(trial.prefix.heads_match(&prefix));
        for (name, code, exit) in DEFECTS {
            assert_eq!(store.refuse(name).unwrap(), (code, exit));
        }
        let cut = store.commit(2).unwrap();
        let committed = cut.anchor;
        let state = trial.events.projected(2).unwrap();
        assert!(trial.settled.matches(&committed, &state));
        // An unchanged balance and the same event counts can conceal a
        // changed draw instant. The independent comparison must catch it.
        let mut shifted = History::new().unwrap();
        for event in &mut shifted.settle {
            if let P::Trust(TrustEvent::RecordDistribution { at: when, .. }) = event {
                *when = DcInstant::from_micros(at(7).as_micros() + 1);
            }
        }
        let shifted = shifted.projected(2).unwrap();
        assert_eq!(shifted.applied_per_cell, state.applied_per_cell);
        assert_eq!(shifted.state_digest_v5(), state.state_digest_v5());
        assert_ne!(shifted.state_digest_v6(), state.state_digest_v6());
        assert!(!trial.settled.matches(&committed, &shifted));
        assert!(!trial.settled.matches(&prefix, &state));
        assert!(
            !trial
                .settled
                .matches(&committed, &trial.events.projected(1).unwrap())
        );
        let mut missing = committed.clone();
        missing.0.pop();
        assert!(!trial.settled.heads_match(&missing));
        let mut duplicate = committed.clone();
        duplicate.0[0] = duplicate.0[1];
        assert!(!trial.settled.heads_match(&duplicate));
        let mut incorrect = committed.clone();
        incorrect.0[0].1 = u64::MAX;
        assert!(!trial.settled.heads_match(&incorrect));
        assert_eq!(
            cut.mismatches,
            BTreeMap::from([
                ("omitted_event_cell", RegisterCellKind::Custody),
                ("stale_summary_cell", RegisterCellKind::Trust),
            ])
        );
        assert_eq!(trial.challenge(&committed, &state).unwrap(), cut.mismatches);
        let mut incomplete = History::new().unwrap();
        incomplete.settle.pop().unwrap();
        assert!(
            trial
                .challenge(&committed, &incomplete.projected(2).unwrap())
                .is_err()
        );
        let mut stale = state.clone();
        stale
            .trusts
            .get_mut(&TrustId::mint(ACCOUNT))
            .unwrap()
            .trustee_role = RoleId::mint("other_trustee").unwrap();
        assert_eq!(state.state_digest(), stale.state_digest());
        assert_eq!(state.compare_state(&stale), Err(RegisterCellKind::Trust));
        assert!(trial.challenge(&committed, &stale).is_err());
        let receipt = store.retry(2).unwrap();
        let final_cut = store.commit(3).unwrap();
        assert!(final_cut.mismatches.is_empty());
        let final_cut = final_cut.anchor;
        assert!(trial.recovered.heads_match(&final_cut));
        assert_eq!(receipt, store.retry(3).unwrap());
        assert_ne!(
            committed.to_anchor_ref().unwrap(),
            final_cut.to_anchor_ref().unwrap()
        );
    }
}
