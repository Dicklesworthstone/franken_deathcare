//! A summary is useful for a read but cannot authorize the next transition.
#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, CohortKey, ContractId, Digest32, EditionId, OccurrenceId, OperatorId, PriceListDigest,
    RemainsUnitId, ResourceId, RightId, RoleId, SectionId, SiteId, SpaceId, TagDigest,
    TenantDecedentKey, TenantPartyKey, TrustId,
};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::time::DcInstant;
use fdcare_world::registers::{
    CaseChannel, CaseEvent, ContractEvent, CustodyEvent, CustodyLocation, CustodyState,
    HoldingBreach, LineageEventId, NoopRegisterTraceSink, ProviderCaseId, RegisterCellKind as Cell,
    RegisterPayload as P, RemainsForm, SimMaturityEvidence, SpaceEvent, TrustEvent, TrustKindTag,
    TrustPosting, TrustPostingKind, WorldRegisterProjection as View,
};

fn at(n: i64) -> DcInstant {
    DcInstant::from_micros(n)
}

fn party(n: u8) -> TenantPartyKey {
    TenantPartyKey::derive_from_salt_and_nonce(&[8; 32], &[n; 32])
}

fn decedent(n: u8) -> TenantDecedentKey {
    TenantDecedentKey::derive_from_salt_and_nonce(&[9; 32], &[n; 32])
}

fn case(n: u8) -> ProviderCaseId {
    ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(u64::from(n)))
}

fn open(n: u8) -> P {
    P::Case(CaseEvent::OpenEpisode {
        provider_case: case(n),
        site: SiteId::mint(1),
        decedent: decedent(n),
        channel: CaseChannel::AtNeed,
        authorizing_role: RoleId::mint("authorizing_agent").unwrap(),
        opened_at: at(0),
    })
}

fn usd(minor: i128) -> PositiveMoney {
    PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), minor)).unwrap()
}

fn payment(id: u64) -> P {
    P::Contract(ContractEvent::RecordPayment {
        contract: ContractId::mint(1),
        payment_id: id,
        amount: usd(100),
        deposit_due_at: at(500),
        at: at(5),
    })
}

fn history() -> Vec<P> {
    let site = SiteId::mint(1);
    let space = SpaceId::new(site, SectionId::mint(1), 1);
    let act_ref = Digest32::blake3(b"observed Sim event");
    let edition = EditionId::mint("ED-US-TX-2026-V1").unwrap();
    vec![
        open(1),
        open(2),
        P::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(1),
            unit: RemainsUnitId::mint(1),
            provider_case: case(1),
            decedent: decedent(1),
            form: RemainsForm::Body,
            tag: TagDigest::from_digest(act_ref),
            location: CustodyLocation {
                site,
                bay: ResourceId::mint(1),
                refrigerated: false,
            },
            holder: RoleId::mint("director").unwrap(),
            destination_digest: None,
            stage1_act_ref: act_ref,
            at: at(1),
        }),
        P::Contract(ContractEvent::ExecuteContract {
            contract: ContractId::mint(1),
            operator: OperatorId::mint(1),
            purchaser: party(1),
            beneficiary: party(2),
            edition: edition.clone(),
            price_list: PriceListDigest::from_digest(act_ref),
            contract_total: usd(500_000),
            cohort: CohortKey::mint("2026Q1-65_74-F-TRUST").unwrap(),
            act_ref,
            at: at(1),
        }),
        payment(7),
        P::Space(SpaceEvent::DevelopSpace {
            space,
            capacity: 1,
            project_id: 12,
            at: at(1),
        }),
        P::Space(SpaceEvent::DesignateSaleable {
            space,
            act_ref,
            at: at(2),
        }),
        P::Space(SpaceEvent::IssueRight {
            right: RightId::mint(1),
            space,
            holder: party(1),
            contract: Some(ContractId::mint(1)),
            slots: 1,
            act_ref,
            at: at(3),
        }),
        P::Trust(TrustEvent::EstablishTrust {
            trust: TrustId::mint(1),
            kind: TrustKindTag::PerpetualCare,
            site,
            edition,
            trustee_role: RoleId::mint("trustee").unwrap(),
            currency: FaUnitRef::usd(),
            at: at(1),
        }),
    ]
}

fn fold(events: &[P]) -> View {
    let mut state = View::new();
    for p in events {
        state
            .apply_canonical_bytes(
                p.cell_kind(),
                &p.to_canonical_bytes(),
                &mut NoopRegisterTraceSink,
            )
            .unwrap();
    }
    state
}

fn different(a: &View, b: &View, cell: Cell) {
    assert_eq!(a.applied_per_cell, b.applied_per_cell);
    assert_ne!(a, b);
    assert_eq!(a.compare_state(b), Err(cell));
    assert_eq!(b.compare_state(a), Err(cell));
}

#[test]
fn the_summary_misses_individual_decision_fields_in_all_five_cells() {
    let base = fold(&history());
    let missed = |cell, change: fn(&mut View)| {
        let mut other = base.clone();
        change(&mut other);
        assert_eq!(base.state_digest(), other.state_digest());
        different(&base, &other, cell);
        other
    };
    missed(Cell::Case, |v| {
        v.cases.get_mut(&case(1)).unwrap().channel = CaseChannel::DirectBrand
    });
    missed(Cell::Case, |v| {
        v.cases.get_mut(&case(1)).unwrap().authorizing_role = RoleId::mint("other_agent").unwrap()
    });
    missed(Cell::Case, |v| v.provider_decedent_index.clear());
    let zero = missed(Cell::Custody, |v| {
        v.units.values_mut().next().unwrap().destination_digest =
            Some(Digest32::from_bytes([0; 32]))
    });
    assert_ne!(base.state_digest_v2(), zero.state_digest_v2());
    missed(Cell::Custody, |v| {
        v.units.values_mut().next().unwrap().origin_at = at(0)
    });
    missed(Cell::Custody, |v| {
        v.units.values_mut().next().unwrap().custody_since = at(2)
    });
    missed(Cell::Custody, |v| {
        v.units.values_mut().next().unwrap().holding_breach = Some(HoldingBreach {
            started_at: at(1),
            due_at: at(86_400_000_001),
            observed_at: at(86_400_000_002),
            limit_hours: 24,
        })
    });
    missed(Cell::Space, |v| {
        v.spaces.values_mut().next().unwrap().project_id = 13
    });
    missed(Cell::Space, |v| {
        v.rights.values_mut().next().unwrap().contract = None
    });
    missed(Cell::Space, |v| {
        v.rights.values_mut().next().unwrap().issued_at = at(4)
    });
    missed(Cell::Contract, |v| {
        v.contracts.values_mut().next().unwrap().edition =
            EditionId::mint("ED-US-TX-2026-V2").unwrap()
    });
    missed(Cell::Contract, |v| {
        v.contracts.values_mut().next().unwrap().price_list =
            PriceListDigest::from_digest(Digest32::blake3(b"other list"))
    });
    missed(Cell::Contract, |v| {
        v.contracts.values_mut().next().unwrap().contract_total =
            PositiveMoney::new(Money::from_minor(FaUnitRef::cad(), 500_000)).unwrap()
    });
    missed(Cell::Contract, |v| {
        v.contracts.values_mut().next().unwrap().cohort =
            CohortKey::mint("2026Q2-65_74-F-TRUST").unwrap()
    });
    missed(Cell::Contract, |v| {
        v.contracts.values_mut().next().unwrap().maturity_evidence = Some(SimMaturityEvidence {
            contract: ContractId::mint(1),
            beneficiary: party(2),
            provider_case: case(1),
            decedent: decedent(1),
            occurrence: OccurrenceId::mint(1),
            evidence_ref: Digest32::blake3(b"match"),
            act_ref: Digest32::blake3(b"performed"),
            performed_at: at(6),
        })
    });
    missed(Cell::Trust, |v| {
        v.trusts.values_mut().next().unwrap().trustee_role = RoleId::mint("other_trustee").unwrap()
    });
    missed(Cell::Trust, |v| {
        v.trusts.values_mut().next().unwrap().edition = EditionId::mint("ED-US-TX-2026-V2").unwrap()
    });
    missed(Cell::Trust, |v| {
        v.trusts.values_mut().next().unwrap().established_at = at(2)
    });
    missed(Cell::Trust, |v| {
        v.trusts.values_mut().next().unwrap().has_postings = true
    });
    missed(Cell::Trust, |v| {
        v.trusts
            .values_mut()
            .next()
            .unwrap()
            .latest_contract_deposit
            .insert(ContractId::mint(1), at(5));
    });
    // When a posting takes effect decides what a later debit may draw. The summary and v5 miss it; v6 binds it.
    let timed = missed(Cell::Trust, |v| {
        v.trusts.values_mut().next().unwrap().postings.push(TrustPosting {
            at: at(5),
            kind: TrustPostingKind::Income,
            minor: 0,
        });
    });
    assert_eq!(base.state_digest_v5(), timed.state_digest_v5());
    assert_ne!(base.state_digest_v6(), timed.state_digest_v6());
}

#[test]
fn valid_equal_summary_histories_disagree_on_the_next_credit() {
    let original = history();
    let mut changed = original.clone();
    if let Some(P::Trust(TrustEvent::EstablishTrust { currency, .. })) = changed.last_mut() {
        *currency = FaUnitRef::cad();
    }
    let mut dollars = fold(&original);
    let mut other = fold(&changed);
    assert_eq!(dollars.state_digest(), other.state_digest());
    assert_eq!(dollars.state_digest_v5(), other.state_digest_v5());
    different(&dollars, &other, Cell::Trust);
    let credit = P::Trust(TrustEvent::RecordIncomeOrGain {
        trust: TrustId::mint(1),
        signed_amount: Money::from_minor(FaUnitRef::usd(), 250),
        flow_source_digest: Digest32::blake3(b"synthetic income"),
        at: at(6),
    });
    dollars
        .apply_payload(&credit, &mut NoopRegisterTraceSink)
        .unwrap();
    let refusal = other
        .apply_payload(&credit, &mut NoopRegisterTraceSink)
        .unwrap_err();
    assert_eq!((refusal.code(), refusal.exit_code()), (140, 3));
    assert_eq!(dollars.trusts[&TrustId::mint(1)].income_minor, 250);
    assert_eq!(other, fold(&changed));
    let mut unrelated = original.clone();
    for event in &mut unrelated {
        if let P::Space(SpaceEvent::IssueRight { contract, .. }) = event {
            *contract = None;
        }
    }
    let mut linked = fold(&original);
    let mut independent = fold(&unrelated);
    assert_eq!(linked.state_digest(), independent.state_digest());
    different(&linked, &independent, Cell::Space);
    let sale = P::Trust(TrustEvent::RecordDeposit {
        trust: TrustId::mint(1),
        source_contract: Some(ContractId::mint(1)),
        source_right: Some(RightId::mint(1)),
        amount: usd(500),
        edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
        computed_digest: Digest32::blake3(b"synthetic deposit"),
        at: at(7),
    });
    linked
        .apply_payload(&sale, &mut NoopRegisterTraceSink)
        .unwrap();
    assert_eq!(
        independent
            .apply_payload(&sale, &mut NoopRegisterTraceSink)
            .unwrap_err()
            .code(),
        140
    );
}

#[test]
fn insertion_order_is_irrelevant_but_payment_identity_and_open_clocks_are_not() {
    let mut events = history();
    let mut a = fold(&events);
    events.swap(0, 1);
    let mut b = fold(&events);
    assert_eq!(a.compare_state(&b), Ok(()));
    assert_eq!(a, b);
    for event in &mut events {
        if matches!(event, P::Contract(ContractEvent::RecordPayment { .. })) {
            *event = payment(8);
        }
    }
    let mut different_payment = fold(&events);
    different(&a, &different_payment, Cell::Contract);
    assert_eq!(
        a.apply_payload(&payment(7), &mut NoopRegisterTraceSink)
            .unwrap_err()
            .code(),
        176
    );
    different_payment
        .apply_payload(&payment(7), &mut NoopRegisterTraceSink)
        .unwrap();
    if let CustodyState::InCustody { ambient_since, .. } =
        &mut b.units.values_mut().next().unwrap().custody
    {
        *ambient_since = Some(at(0));
    }
    different(&a, &b, Cell::Custody);
    for cell in Cell::ALL_FIVE {
        let mut counted = View::new();
        counted.applied_per_cell.insert(cell, 0);
        assert_eq!(View::new().compare_state(&counted), Err(cell));
    }
}
