//! A deliberately small accounting model for this script only. No projection,
//! ledger reader or register transition participates in predicting a decision.

use super::*;
use fdcare_world::registers::ContractStatusTag;
use history::{ACCOUNT, COHORT, CONTRACT, RIGHT, SITE, at, case, grave};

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
    verified: bool,
    missed: Option<(DcInstant, DcInstant, DcInstant)>,
}

impl Unit {
    fn deadline(&self) -> Option<DcInstant> {
        self.ambient.map(|start| DcInstant::from_micros(start.as_micros() + 24 * MICROS_PER_HOUR))
    }

    fn check(&self, seen: &ProjectedRemainsUnit) -> bool {
        let position = match (&self.position, &seen.custody) {
            (Position::Held(who, place), CustodyState::InCustody { holder, location, ambient_since }) =>
                (who, place, &self.ambient) == (holder, location, ambient_since),
            (Position::Buried(expected), CustodyState::Interred { space }) => expected == space,
            _ => false,
        };
        position && self.owner == seen.provider_case && self.since == seen.custody_since
            && self.verified == seen.stage2_verified
            && self.missed == seen.holding_breach.map(|b| (b.started_at,b.due_at,b.observed_at))
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub(super) struct Expected {
    heads: BTreeMap<CellId, u64>,
    cases: BTreeMap<ProviderCaseId, CaseEpisodeStatus>,
    units: BTreeMap<RemainsUnitId, Unit>,
    legs: usize,
    right: Option<(RightId, ContractId, DcInstant)>,
    slot: Option<(RemainsUnitId, SpaceId, DcInstant, Digest32)>,
    performed: Option<(ProviderCaseId, OccurrenceId, DcInstant, Digest32)>,
    matched: Option<(ProviderCaseId, DcInstant)>,
    payments: i128,
    pub principal: i128,
    income: i128,
    draws: i128,
}

impl Expected {
    pub fn available(&self) -> i128 {
        self.income - self.draws
    }

    pub fn refrigerated(&self) -> usize {
        self.units.values().filter(|u| matches!(&u.position, Position::Held(_, loc) if loc.refrigerated)).count()
    }

    pub fn next(&self, events: &[P]) -> Result<Self, u16> {
        let mut next = self.clone();
        *next.heads.entry(CellId::OperationJournal).or_default() += 1;
        for event in events {
            let cell = match event {
                P::Case(_) => CellId::Case,
                P::Space(_) => CellId::Space,
                P::Contract(_) => CellId::Contract,
                P::Trust(_) => CellId::Trust,
                P::Custody(_) => CellId::Custody,
            };
            *next.heads.entry(cell).or_default() += 1;
            next.observe(event)?;
        }
        let buried = next.units.iter().filter_map(|(id,u)| match u.position {
            Position::Buried(space) => Some((*id, space, u.since)),
            _ => None,
        }).collect::<Vec<_>>();
        if buried != next.slot.map(|(id, space, t, _)| (id, space, t)).into_iter().collect::<Vec<_>>()
            || next.units.len()!=next.cases.len() || next.refrigerated()>4 || next.available()<0
            || next.units.values().any(|u| matches!(u.position, Position::Offered(..) | Position::Missing(..)))
        {
            return Err(120);
        }
        Ok(next)
    }

    fn observe(&mut self, event: &P) -> Result<(), u16> {
        match event {
            P::Case(CaseEvent::OpenEpisode { provider_case, .. }) => {
                if self.cases.insert(*provider_case, CaseEpisodeStatus::Open).is_some() {return Err(120);}
            }
            P::Case(CaseEvent::UpdateStatus { provider_case, status, .. }) =>
                *self.cases.get_mut(provider_case).ok_or(120u16)? = *status,
            P::Space(SpaceEvent::DevelopSpace { .. } | SpaceEvent::DesignateSaleable { .. })
            | P::Trust(TrustEvent::EstablishTrust{ .. })
            | P::Custody(CustodyEvent::RegisterCoolerCapacity { .. }) => {}
            P::Space(SpaceEvent::IssueRight { right, contract: Some(contract), at, .. }) =>
                self.right = Some((*right, *contract, *at)),
            P::Space(SpaceEvent::RecordInterment { unit, space, at, right, release_act_ref, .. }) => {
                if !self.right.is_some_and(|(id,_,t)| id==*right && t<=*at) || self.slot.is_some() {
                    return Err(120);
                }
                self.slot = Some((*unit, *space, *at, *release_act_ref));
            }
            P::Contract(ContractEvent::ExecuteContract { cohort, .. }) => {
                if cohort.as_str()!=COHORT {return Err(175);}
            }
            P::Contract(ContractEvent::RecordPayment { amount, .. }) => self.payments += amount.mantissa(),
            P::Contract(ContractEvent::ObserveSimMaturity(e)) =>
                self.performed = Some((e.provider_case,e.occurrence,e.performed_at,e.act_ref)),
            P::Contract(ContractEvent::RecordMaturityMatch { provider_case, occurrence, at, attested_act_ref, .. }) => {
                if !self.performed.is_some_and(|(id, op, t, act)|
                    (id,op,Some(act))==(*provider_case,*occurrence,*attested_act_ref) && t<=*at) {
                    return Err(179);
                }
                self.matched = Some((*provider_case,*at));
            }
            P::Trust(TrustEvent::RecordDeposit { source_contract, source_right, at, amount, .. }) => {
                if !self.right.is_some_and(|(r,c,t)| (Some(r),Some(c))==(*source_right,*source_contract) && t<=*at) {
                    return Err(140);
                }
                self.principal += amount.mantissa();
            }
            P::Trust(TrustEvent::RecordIncomeOrGain { signed_amount, .. }) =>
                self.income += signed_amount.mantissa(),
            P::Trust(TrustEvent::RecordDistribution { amount, .. }) => {
                if amount.mantissa() > self.available() {return Err(142);}
                self.draws += amount.mantissa();
            }
            P::Custody(CustodyEvent::IntakeUnit { unit, provider_case, holder, location, at, .. }) => {
                let record = Unit {
                    owner:*provider_case, position:Position::Held(holder.clone(),*location),
                    since:*at, ambient:(!location.refrigerated).then_some(*at), verified:false, missed:None,
                };
                if !self.cases.contains_key(provider_case) || self.units.insert(*unit,record).is_some() {return Err(120);}
            }
            P::Custody(custody) => self.move_unit(custody)?,
            _ => return Err(120),
        }
        Ok(())
    }

    fn move_unit(&mut self, event: &CustodyEvent) -> Result<(),u16> {
        use CustodyEvent::*;
        let (&id,&t) = match event {
            RecordGiveLeg{unit,at,..} | RecordReceiveLeg{unit,at,..} | MoveStorage{unit,at,..}
            | RecordStage2Identity{unit,at,..} | InterUnit{unit,at,..}
            | OpenDiscrepancy{unit,at,..} | CloseDiscrepancy{unit,at,..} => (unit,at),
            _ => return Err(120),
        };
        let unit = self.units.get_mut(&id).ok_or(120u16)?;
        if t<unit.since {return Err(120);}
        unit.position = match (event,&unit.position) {
            (RecordGiveLeg { occurrence, from_holder, to_holder, from_location, countersign_by, .. },
             Position::Held(holder,loc)) if holder==from_holder && loc==from_location && t<*countersign_by => {
                self.legs += 1;
                Position::Offered(*occurrence,to_holder.clone(),*countersign_by)
            }
            (RecordReceiveLeg { occurrence, receiver_holder, to_location, .. },
             Position::Offered(op,to,by)) if (occurrence,receiver_holder)==(op,to) && t<=*by => {
                self.legs += 1;
                Position::Held(to.clone(),*to_location)
            }
            (MoveStorage { holder, to_location, .. }, Position::Held(current,_)) if holder==current => {
                if unit.deadline().is_some_and(|due| t>due) {return Err(122);}
                if to_location.refrigerated {unit.ambient=None;}
                Position::Held(holder.clone(),*to_location)
            }
            (RecordStage2Identity { .. }, Position::Held(..)) => {
                unit.verified=true;
                return Ok(());
            }
            (InterUnit { space, release_act_ref, .. }, Position::Held(..)) if unit.verified
                 && self.slot==Some((id,*space,t,*release_act_ref)) => Position::Buried(*space),
            (OpenDiscrepancy { discrepancy_id, .. }, Position::Held(holder,_)) =>
                Position::Missing(*discrepancy_id,holder.clone()),
            (CloseDiscrepancy { discrepancy_id, restored_location:Some(place), .. }, Position::Missing(gap,holder))
                if gap==discrepancy_id => {
                if let Some((start,due)) = unit.ambient.zip(unit.deadline()) && t>due {
                    unit.missed=Some((start,due,t));
                }
                if place.refrigerated {unit.ambient=None;}
                Position::Held(holder.clone(),*place)
            }
            _ => return Err(120),
        };
        unit.since=t;
        Ok(())
    }

    fn heads_match(&self, actual: &Anchor) -> bool {
        actual.0.len()==self.heads.len() && self.heads.iter().all(|(&cell,&count)|
            actual.hwm(cell).map(|(seq,_)|seq+1)==Some(count))
    }

    pub fn matches(&self, actual: &Anchor, state: &WorldRegisterProjection) -> bool {
        let Some(trust) = state.trusts.get(&TrustId::mint(ACCOUNT)) else {return false};
        let Some(space) = state.spaces.get(&grave()) else {return false};
        let control = case(2);
        self.heads_match(actual)
            && self.units.len()==state.units.len() && self.units.iter().all(|(id,unit)|
                state.units.get(id).is_some_and(|seen| unit.check(seen)))
            && self.cases.len()==state.cases.len() && self.cases.iter().all(|(id,status)|
                state.cases.get(id).is_some_and(|seen| seen.status==*status))
            && state.cases.get(&control).is_some_and(|c| c.opened_at==at(0) && c.status==CaseEpisodeStatus::Open)
            && self.legs==state.custody_legs.len()
            && self.refrigerated()==state.refrigerated_occupancy(SiteId::mint(SITE)) as usize
            && self.principal==trust.principal_minor && self.income==trust.income_minor
            && self.draws==trust.distributions_minor && self.principal+self.available()==trust.balance_minor()
            && space.occupied_slots.len()==usize::from(self.slot.is_some())
            && space.occupied_slots.get(&0).map(|v|v.0)==self.slot.map(|v|v.0)
            && state.rights.len()==usize::from(self.right.is_some())
            && state.rights.get(&RightId::mint(RIGHT)).map(|r|(r.right,r.contract,r.issued_at,r.used_slots))
                ==self.right.map(|(r,c,t)|(r,Some(c),t,u8::from(self.slot.is_some())))
            && state.contracts.len()==usize::from(self.matched.is_some())
            && state.contracts.get(&ContractId::mint(CONTRACT)).map(|c|(c.matched_case,c.matched_at,c.status,c.payments_minor_total))
                ==self.matched.map(|(id,t)|(Some(id),Some(t),ContractStatusTag::Matured,self.payments))
    }
}
