//! Effective source and account terms must hold on both register intake paths.
#![forbid(unsafe_code)]

use TrustKindTag::{PerpetualCare, PreConstruction, PreneedCemeteryMerchServices, PreneedFuneral};
use fdcare_core::ids::{
    CohortKey, ContractId, Digest32, EditionId, OperatorId, PriceListDigest, RightId, RoleId,
    SectionId, SiteId, SpaceId, TenantPartyKey, TrustId,
};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::time::DcInstant;
use fdcare_world::registers::{
    ContractEvent, ContractStatusTag, NoopRegisterTraceSink, RegisterPayload as P, SpaceEvent,
    TrustEvent, TrustKindTag, WorldRegisterProjection as View,
};

fn at(t: i64) -> DcInstant {
    DcInstant::from_micros(t)
}

fn party(n: u8) -> TenantPartyKey {
    TenantPartyKey::derive_from_salt_and_nonce(&[1; 32], &[n; 32])
}

fn usd(n: i128) -> PositiveMoney {
    PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), n)).unwrap()
}

fn edition() -> EditionId {
    EditionId::mint("ED-US-TX-2026-V1").unwrap()
}

fn evidence() -> Digest32 {
    Digest32::blake3(b"synthetic register observation")
}

fn establish(kind: TrustKindTag) -> TrustEvent {
    TrustEvent::EstablishTrust {
        trust: TrustId::mint(1),
        kind,
        site: SiteId::mint(1),
        edition: edition(),
        trustee_role: RoleId::mint("trustee").unwrap(),
        currency: FaUnitRef::usd(),
        at: at(4),
    }
}

fn contract(id: u64, t: i64) -> ContractEvent {
    ContractEvent::ExecuteContract {
        contract: ContractId::mint(id),
        operator: OperatorId::mint(1),
        purchaser: party(1),
        beneficiary: party(2),
        edition: edition(),
        price_list: PriceListDigest::from_digest(evidence()),
        contract_total: usd(100_000),
        cohort: CohortKey::mint("2026Q1-65_74-F-TRUST").unwrap(),
        act_ref: evidence(),
        at: at(t),
    }
}

fn deposit(t: i64, contract: Option<u64>, right: Option<u64>) -> TrustEvent {
    TrustEvent::RecordDeposit {
        trust: TrustId::mint(1),
        source_contract: contract.map(ContractId::mint),
        source_right: right.map(RightId::mint),
        amount: usd(1_250),
        edition: edition(),
        computed_digest: evidence(),
        at: at(t),
    }
}

fn apply(view: &mut View, payload: P, accepted: bool) {
    let original = view.clone();
    let mut decoded = original.clone();
    let bytes = payload.to_canonical_bytes();
    assert_eq!(P::decode_canonical(&bytes).unwrap(), payload);
    let a = view.apply_payload(&payload, &mut NoopRegisterTraceSink);
    let b = decoded.apply_canonical_bytes(payload.cell_kind(), &bytes, &mut NoopRegisterTraceSink);
    assert_eq!(a, b);
    assert_eq!(*view, decoded);
    if accepted {
        a.unwrap();
        assert_eq!(view.total_applied(), original.total_applied() + 1);
    } else {
        let err = a.expect_err("invalid source must refuse");
        assert_eq!((err.code(), err.exit_code()), (140, 3));
        assert_eq!(*view, original);
    }
}

fn issue(
    view: &mut View,
    n: u32,
    t: i64,
    site: u64,
    project: u64,
    holder: u8,
    contract: Option<u64>,
) {
    let space = SpaceId::new(SiteId::mint(site), SectionId::mint(1), n);
    for event in [
        SpaceEvent::DevelopSpace {
            space,
            capacity: 1,
            project_id: project,
            at: at(0),
        },
        SpaceEvent::DesignateSaleable {
            space,
            act_ref: evidence(),
            at: at(1),
        },
        SpaceEvent::IssueRight {
            right: RightId::mint(u64::from(n)),
            space,
            holder: party(holder),
            contract: contract.map(ContractId::mint),
            slots: 1,
            act_ref: evidence(),
            at: at(t),
        },
    ] {
        apply(view, P::Space(event), true);
    }
}

fn account(kind: TrustKindTag) -> View {
    let mut view = View::new();
    apply(&mut view, P::Trust(establish(kind)), true);
    view
}

#[test]
fn supported_sources_are_specific_to_the_account_and_the_sale() {
    for (kind, contract_only, right_only, both) in [
        (PreneedFuneral, true, false, false),
        (PreneedCemeteryMerchServices, true, false, true),
        (PerpetualCare, false, true, true),
        (PreConstruction, false, true, true),
    ] {
        let mut v = account(kind);
        apply(&mut v, P::Contract(contract(1, 2)), true);
        apply(&mut v, P::Contract(contract(2, 2)), true);
        issue(&mut v, 1, 5, 1, 10, 1, Some(1));
        issue(&mut v, 2, 5, 1, 10, 1, None);
        issue(&mut v, 3, 5, 2, 10, 1, Some(1));
        issue(&mut v, 4, 5, 1, 10, 2, Some(1));
        issue(&mut v, 5, 5, 1, 11, 1, Some(1));
        for (c, r, ok) in [
            (None, None, false),
            (Some(9), None, false),
            (Some(1), Some(9), false),
            (Some(2), Some(1), false),
            (Some(1), Some(2), false),
            (Some(1), Some(3), false),
            (Some(1), Some(4), false),
            (None, Some(4), false),
            (Some(1), None, contract_only),
            (Some(1), Some(1), both),
            (None, Some(1), right_only),
            (None, Some(2), right_only),
            (Some(1), Some(5), both && kind != PreConstruction),
        ] {
            apply(&mut v, P::Trust(deposit(5, c, r)), ok);
        }
        assert_eq!(
            v.trusts[&TrustId::mint(1)].construction_project,
            (kind == PreConstruction).then_some(10)
        );
    }
}

#[test]
fn a_missing_late_or_incompatible_contract_cannot_be_hidden_on_a_right() {
    for mode in 0..5 {
        let mut v = account(PerpetualCare);
        issue(&mut v, 1, 5, 1, 1, 1, Some(1));
        let mut event = contract(1, 2);
        let ContractEvent::ExecuteContract {
            edition,
            contract_total,
            at: start,
            ..
        } = &mut event
        else {
            unreachable!()
        };
        match mode {
            0 => *start = at(7),
            1 => *start = at(6),
            2 => *edition = EditionId::mint("ED-US-TX-2026-V2").unwrap(),
            3 => {
                *contract_total =
                    PositiveMoney::new(Money::from_minor(FaUnitRef::cad(), 100_000)).unwrap()
            }
            _ => *contract_total = usd(1_249),
        }
        for c in [None, Some(1)] {
            apply(&mut v, P::Trust(deposit(6, c, Some(1))), false);
        }
        apply(&mut v, P::Contract(event), true);
        for c in [None, Some(1)] {
            apply(&mut v, P::Trust(deposit(6, c, Some(1))), false);
        }
    }
}

#[test]
fn eligibility_tracks_each_effective_boundary_and_retains_the_latest_use() {
    for status in [ContractStatusTag::Cancelled, ContractStatusTag::Transferred] {
        let mut v = account(PerpetualCare);
        apply(&mut v, P::Contract(contract(1, 2)), true);
        issue(&mut v, 1, 6, 1, 1, 1, Some(1));
        issue(&mut v, 2, 3, 1, 1, 1, None);
        apply(&mut v, P::Trust(deposit(3, None, Some(2))), false);
        apply(&mut v, P::Trust(deposit(4, None, Some(2))), true);
        apply(&mut v, P::Trust(deposit(5, Some(1), Some(1))), false);
        apply(&mut v, P::Trust(deposit(8, None, Some(1))), true);
        apply(&mut v, P::Trust(deposit(6, Some(1), Some(1))), true);
        let end = |t| {
            P::Contract(ContractEvent::UpdateStatus {
                contract: ContractId::mint(1),
                status,
                act_ref: evidence(),
                at: at(t),
            })
        };
        apply(&mut v, end(7), false);
        apply(&mut v, end(8), true);
        apply(&mut v, P::Trust(deposit(7, None, Some(1))), true);
        apply(&mut v, P::Trust(deposit(8, None, Some(1))), false);
        apply(&mut v, P::Trust(deposit(9, Some(1), Some(1))), false);
        assert_eq!(v.trusts[&TrustId::mint(1)].principal_minor, 5_000);
    }
}

#[test]
fn a_computation_reference_does_not_override_account_or_contract_terms() {
    let mut v = account(PreneedFuneral);
    let valid = deposit(6, Some(1), None);
    apply(&mut v, P::Trust(valid.clone()), false);
    apply(&mut v, P::Contract(contract(1, 6)), true);
    apply(&mut v, P::Trust(deposit(5, Some(1), None)), false);
    for mode in 0..5 {
        let mut bad = valid.clone();
        if let TrustEvent::RecordDeposit {
            amount,
            edition,
            trust,
            computed_digest,
            ..
        } = &mut bad
        {
            match mode {
                0 => {
                    *amount =
                        PositiveMoney::new(Money::from_minor(FaUnitRef::cad(), 1_250)).unwrap()
                }
                1 => *edition = EditionId::mint("ED-US-TX-2026-V2").unwrap(),
                2 => *computed_digest = Digest32::from_bytes([0; 32]),
                3 => *trust = TrustId::mint(99),
                _ => *amount = usd(100_001),
            }
        }
        apply(&mut v, P::Trust(bad), false);
    }
    apply(&mut v, P::Trust(valid), true);
    assert_eq!(v.trusts[&TrustId::mint(1)].principal_minor, 1_250);
}

#[test]
fn opening_requires_the_exact_care_establishment_and_a_first_posting() {
    let terms = establish(PerpetualCare);
    let opening = terms
        .opening_care_principal(usd(41_200_000), at(5))
        .unwrap();
    let mut v = account(PerpetualCare);
    assert!(opening.opening_care_principal(usd(1), at(6)).is_err());
    for result in [
        establish(PreConstruction).opening_care_principal(usd(1), at(5)),
        terms.opening_care_principal(usd(1), at(3)),
        terms.opening_care_principal(
            PositiveMoney::new(Money::from_minor(FaUnitRef::cad(), 1)).unwrap(),
            at(5),
        ),
    ] {
        assert_eq!(result.unwrap_err().code(), 140);
    }
    let mut other = terms.clone();
    if let TrustEvent::EstablishTrust { site, .. } = &mut other {
        *site = SiteId::mint(2);
    }
    apply(
        &mut v,
        P::Trust(
            other
                .opening_care_principal(usd(41_200_000), at(5))
                .unwrap(),
        ),
        false,
    );
    for mode in 0..3 {
        let mut bad = opening.clone();
        if let TrustEvent::RecordDeposit {
            amount,
            at: tick,
            computed_digest,
            ..
        } = &mut bad
        {
            match mode {
                0 => *amount = usd(41_200_001),
                1 => *tick = at(6),
                _ => *computed_digest = evidence(),
            }
        }
        apply(&mut v, P::Trust(bad), false);
    }
    let mut used = v.clone();
    for value in [1, -1] {
        apply(
            &mut used,
            P::Trust(TrustEvent::RecordIncomeOrGain {
                trust: TrustId::mint(1),
                signed_amount: Money::from_minor(FaUnitRef::usd(), value),
                flow_source_digest: evidence(),
                at: at(5),
            }),
            true,
        );
    }
    assert_eq!(used.trusts[&TrustId::mint(1)].balance_minor(), 0);
    apply(&mut used, P::Trust(opening.clone()), false);
    apply(&mut v, P::Trust(opening.clone()), true);
    apply(&mut v, P::Trust(opening), false);
    assert_eq!(v.trusts[&TrustId::mint(1)].principal_minor, 41_200_000);
}
