//! Synthetic observations only. Neither store invents a missing performed act.

use super::*;
use fdcare_world::registers::SimMaturityEvidence;

pub(super) const SEED: u64 = 185;
pub(super) const BASE: i64 = 1_796_083_200;
pub(super) const SITE: u64 = 10;
pub(super) const ACCOUNT: u64 = 900;
pub(super) const CONTRACT: u64 = 501;
pub(super) const RIGHT: u64 = 7001;
pub(super) const COHORT: &str = "2026Q1-65_74-F-TRUST";
pub(super) const DEFECTS: [(&str, u16, u8); 6] = [
    ("holder", 120, 3),
    ("overdue", 122, 3),
    ("cohort", 175, 7),
    ("match", 179, 3),
    ("right", 140, 3),
    ("draw", 142, 3),
];

pub(super) fn at(hour: i64) -> DcInstant {
    DcInstant::from_micros((BASE + hour * 3600) * 1_000_000)
}

pub(super) fn case(n: u64) -> ProviderCaseId {
    ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(n))
}

pub(super) fn grave() -> SpaceId {
    SpaceId::new(SiteId::mint(SITE), SectionId::mint(2), 14)
}

fn location(n: u64, refrigerated: bool) -> CustodyLocation {
    CustodyLocation { site: SiteId::mint(SITE), bay: ResourceId::mint(n), refrigerated }
}

pub(super) struct History {
    pub prefix: Vec<P>,
    pub settle: Vec<P>,
    pub recovery: Vec<P>,
}

impl History {
    pub fn new() -> ResultOf<Self> {
        let site = SiteId::mint(SITE);
        let contract = ContractId::mint(CONTRACT);
        let trust = TrustId::mint(ACCOUNT);
        let right = RightId::mint(RIGHT);
        let edition = EditionId::mint("ED-US-TX-2026-V1")?;
        let act = |tag: &[u8], n| sim_digest(tag, SEED, n);
        let unit = RemainsUnitId::mint(101);
        let tag = sim_tag_digest(SEED, 101);
        let space = grave();
        let mut prefix = Vec::new();
        for n in 1..=3 {
            prefix.push(P::Case(CaseEvent::OpenEpisode {
                provider_case: case(n), site, decedent: sim_decedent_key(SEED,n),
                channel: CaseChannel::AtNeed, authorizing_role: sim_role("authorizing_agent"), opened_at: at(0),
            }));
        }
        prefix.extend([
            P::Space(SpaceEvent::DevelopSpace { space, capacity: 1, project_id: 185, at: at(0) }),
            P::Space(SpaceEvent::DesignateSaleable { space, act_ref: act(b"saleable",1), at: at(1) }),
            P::Trust(TrustEvent::EstablishTrust {
                trust, kind: TrustKindTag::PerpetualCare, site, edition: edition.clone(),
                trustee_role: sim_role("trustee"), currency: FaUnitRef::usd(), at: at(0),
            }),
            P::Trust(TrustEvent::RecordIncomeOrGain {
                trust, signed_amount: Money::from_minor(FaUnitRef::usd(),4_000),
                flow_source_digest: act(b"care-income",1), at: at(2),
            }),
            P::Custody(CustodyEvent::RegisterCoolerCapacity { site, rated_bays: 4, at: at(0) }),
        ]);
        for n in 1..=3 {
            prefix.push(P::Custody(CustodyEvent::IntakeUnit {
                event_id: LineageEventId::mint(n), unit: RemainsUnitId::mint(100+n),
                provider_case: case(n), decedent: sim_decedent_key(SEED,n), form: RemainsForm::Body,
                tag: sim_tag_digest(SEED,100+n), location: location(n,n==2), holder: sim_role("intake"),
                destination_digest: None, stage1_act_ref: act(b"intake",n), at: at(0),
            }));
        }
        for (id, start, from, to) in [
            (1,1,"intake","transport"),
            (3,3,"transport","director"),
        ] {
            let occurrence = OccurrenceId::mint(id);
            prefix.extend([
                P::Custody(CustodyEvent::RecordGiveLeg {
                    leg_id: CustodyLegId::mint(id), occurrence, unit, tag,
                    from_holder: sim_role(from), to_holder: sim_role(to), from_location: location(1,false),
                    at: at(start), countersign_by: at(start+1),
                }),
                P::Custody(CustodyEvent::RecordReceiveLeg {
                    leg_id: CustodyLegId::mint(id+1), occurrence, unit, tag,
                    receiver_holder: sim_role(to), to_location: location(1,false), at: at(start+1),
                }),
            ]);
        }
        let decedent = sim_decedent_key(SEED,1);
        let beneficiary = sim_party_key(SEED,2);
        let purchaser = sim_party_key(SEED,1);
        let provider_case = case(1);
        let occurrence = OccurrenceId::mint(10);
        let act_ref = act(b"performed-match",1);
        let release_act_ref = act(b"interment",1);
        // Canonical cross-cell order: case, space, contract, trust, custody.
        let settle = vec![
            P::Case(CaseEvent::UpdateStatus {
                provider_case, status: CaseEpisodeStatus::DispositionScheduled, recorded_at: at(5),
            }),
            P::Space(SpaceEvent::IssueRight {
                right, space, holder: purchaser, contract: Some(contract), slots: 1,
                act_ref: act(b"sale",1), at: at(3),
            }),
            P::Space(SpaceEvent::RecordInterment {
                right, space, unit, provider_case, slot_index: 0, stage2_tag: tag, release_act_ref, at: at(7),
            }),
            P::Contract(ContractEvent::ExecuteContract {
                contract, operator: OperatorId::mint(1), purchaser, beneficiary, edition: edition.clone(),
                price_list: PriceListDigest::from_digest(act(b"gpl",1)), contract_total: usd_positive(500_000),
                cohort: CohortKey::mint(COHORT)?, act_ref: act(b"contract",1), at: at(1),
            }),
            P::Contract(ContractEvent::RecordPayment {
                contract, payment_id: 1, amount: usd_positive(500_000), at: at(2), deposit_due_at: at(24*30+2),
            }),
            P::Contract(ContractEvent::ObserveSimMaturity(SimMaturityEvidence {
                contract, beneficiary, provider_case, decedent, occurrence, evidence_ref: act(b"match",1),
                act_ref, performed_at: at(4),
            })),
            P::Contract(ContractEvent::RecordMaturityMatch {
                contract, provider_case, decedent, occurrence, attested_act_ref: Some(act_ref), at: at(5),
            }),
            P::Trust(TrustEvent::RecordDeposit {
                trust, source_contract: Some(contract), source_right: Some(right), amount: usd_positive(125_000),
                edition, computed_digest: act(b"observed-care-deposit",1), at: at(6),
            }),
            P::Trust(TrustEvent::RecordDistribution {
                trust, amount: usd_positive(2_500), act_ref: act(b"distribution",1), at: at(7),
            }),
            P::Custody(CustodyEvent::MoveStorage {
                unit, tag, holder: sim_role("director"), to_location: location(1,true),
                holding_limit_hours: 24, at: at(5),
            }),
            P::Custody(CustodyEvent::RecordStage2Identity {
                unit, tag, act_ref: act(b"stage2",1), at: at(6),
            }),
            P::Custody(CustodyEvent::InterUnit {
                unit, space, tag, holding_limit_hours: 24, release_act_ref, at: at(7),
            }),
        ];
        // A physical recovery of unit 103 is retained even though the same
        // delay would have refused a proposed move of 101 above.
        let discrepancy_id = DiscrepancyId::mint(185);
        let unit = RemainsUnitId::mint(103);
        let recovery = vec![
            P::Custody(CustodyEvent::OpenDiscrepancy {
                discrepancy_id, unit, kind: DiscrepancyKind::RestoreGap, at: at(23),
            }),
            P::Custody(CustodyEvent::CloseDiscrepancy {
                discrepancy_id, unit, restored_holder: None, restored_location: Some(location(4,true)),
                act_ref: act(b"observed-recovery",3), at: at(25),
            }),
        ];
        Ok(Self { prefix, settle, recovery })
    }

    pub fn change(&self, defect: &str) -> ResultOf<Vec<P>> {
        let mut events = self.settle.clone();
        for event in &mut events {
            match (defect, event) {
                ("holder", P::Custody(CustodyEvent::MoveStorage { at: when, .. })) => *when = at(3),
                ("overdue", P::Custody(CustodyEvent::MoveStorage { at: when, .. })) => *when = at(25),
                ("cohort", P::Contract(ContractEvent::ExecuteContract { cohort, .. })) =>
                    *cohort = CohortKey::mint("2026Q1-65_74-F-TRUST-private")?,
                ("match", P::Contract(ContractEvent::RecordMaturityMatch { occurrence, .. })) =>
                    *occurrence = OccurrenceId::mint(11),
                ("right", P::Trust(TrustEvent::RecordDeposit { source_right, .. })) =>
                    *source_right = Some(RightId::mint(RIGHT+1)),
                ("draw", P::Trust(TrustEvent::RecordDistribution { amount, .. })) =>
                    *amount = usd_positive(4_001),
                ("conflict", P::Trust(TrustEvent::RecordDeposit { amount, .. })) =>
                    *amount = usd_positive(125_001),
                _ => {}
            }
        }
        if self.settle.iter().zip(&events).filter(|(a,b)| a!=b).count() != 1 {
            return Err("restart counterexample must change just one event".into());
        }
        Ok(events)
    }
}
