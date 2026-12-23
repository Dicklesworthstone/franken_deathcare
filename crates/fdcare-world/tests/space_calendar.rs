//! Effective cemetery time is independent of when a Sim observation is appended.
#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CaseId, Digest32, EditionId, OperatorId, RemainsUnitId, RightId, RoleId, SectionId, SiteId,
    SpaceId, TagDigest, TenantPartyKey, TrustId,
};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::time::DcInstant;
use fdcare_world::registers::{
    NoopRegisterTraceSink, ProviderCaseId, RegisterCellKind, RegisterPayload, SpaceEvent,
    TrustEvent, TrustKindTag, WorldRegisterProjection,
};

type View = WorldRegisterProjection;

fn at(tick: i64) -> DcInstant {
    DcInstant::from_micros(tick)
}

fn space(id: u32) -> SpaceId {
    SpaceId::new(SiteId::mint(1), SectionId::mint(2), id)
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Develop,
    Designate,
    Sell(u64),
    Impair,
    Restore,
    Cancel(u64),
    Inter(u64),
}

use Step::*;

fn event(id: u32, tick: i64, step: Step) -> RegisterPayload {
    let space = space(id);
    let at = at(tick);
    let act_ref = Digest32::blake3(b"sim calendar evidence");
    RegisterPayload::Space(match step {
        Develop => SpaceEvent::DevelopSpace {
            space,
            capacity: 1,
            project_id: 1,
            at,
        },
        Designate => SpaceEvent::DesignateSaleable { space, act_ref, at },
        Sell(n) => SpaceEvent::IssueRight {
            right: RightId::mint(n),
            space,
            holder: TenantPartyKey::derive_from_salt_and_nonce(&[7; 32], &[9; 32]),
            contract: None,
            slots: 1,
            act_ref,
            at,
        },
        Impair => SpaceEvent::ImpairSpace {
            space,
            evidence_digest: act_ref,
            at,
        },
        Restore => SpaceEvent::RestoreSpace {
            space,
            work_id: 1,
            evidence_digest: act_ref,
            at,
        },
        Cancel(n) => SpaceEvent::CancelRight {
            right: RightId::mint(n),
            act_ref,
            at,
        },
        Inter(n) => SpaceEvent::RecordInterment {
            right: RightId::mint(n),
            space,
            provider_case: ProviderCaseId::new(OperatorId::mint(2), CaseId::mint(3)),
            unit: RemainsUnitId::mint(7),
            slot_index: 0,
            stage2_tag: TagDigest::from_digest(act_ref),
            release_act_ref: act_ref,
            at,
        },
    })
}

// Compare the two real intake paths at every prefix, including atomic refusals.
fn apply(view: &mut View, payload: RegisterPayload, refusal: Option<u16>) {
    let before = view.clone();
    let bytes = payload.to_canonical_bytes();
    assert_eq!(RegisterPayload::decode_canonical(&bytes).unwrap(), payload);
    let typed = view.apply_payload(&payload, &mut NoopRegisterTraceSink);
    let mut decoded = before.clone();
    let canonical =
        decoded.apply_canonical_bytes(payload.cell_kind(), &bytes, &mut NoopRegisterTraceSink);
    assert_eq!(typed, canonical);
    assert_eq!(&decoded, view);
    match refusal {
        Some(code) => {
            let error = typed.unwrap_err();
            assert_eq!((error.code(), error.exit_code()), (code, 3));
            assert_eq!(*view, before);
            assert_eq!(view.state_digest_v5(), before.state_digest_v5());
        }
        None => {
            typed.unwrap();
            assert_eq!(view.total_applied(), before.total_applied() + 1);
        }
    }
}

fn history(events: &[(i64, Step)]) -> View {
    let mut view = View::new();
    for &(tick, step) in events {
        apply(&mut view, event(1, tick, step), None);
    }
    view
}

#[test]
fn one_tick_before_equal_and_after_every_prerequisite() {
    let designated = [(0, Develop), (10, Designate)];
    for offset in [-1, 0, 1] {
        let illegal = (offset < 0).then_some(130);
        for first in [Designate, Impair] {
            let mut v = history(&[(10, Develop)]);
            apply(&mut v, event(1, 10 + offset, first), illegal);
        }
        apply(
            &mut history(&designated),
            event(1, 10 + offset, Sell(7)),
            illegal,
        );
        let mut broken = history(&[(0, Develop), (10, Impair)]);
        apply(&mut broken, event(1, 10 + offset, Restore), illegal);
        let mut restored = history(&[(0, Develop), (1, Designate), (5, Impair), (10, Restore)]);
        apply(&mut restored, event(1, 10 + offset, Sell(7)), illegal);
        let mut sold = history(&[(0, Develop), (1, Designate), (10, Sell(7))]);
        apply(&mut sold.clone(), event(1, 10 + offset, Cancel(7)), illegal);
        apply(&mut sold, event(1, 10 + offset, Inter(7)), illegal);
        let mut reopened = history(&[(0, Develop), (1, Designate), (3, Sell(7)), (10, Cancel(7))]);
        apply(
            &mut reopened,
            event(1, 10 + offset, Sell(8)),
            (offset < 0).then_some(134),
        );
        assert_eq!(
            reopened.rights[&RightId::mint(7)].cancelled_at,
            Some(at(10))
        );
        let mut restored_right = history(&[
            (0, Develop),
            (1, Designate),
            (2, Sell(7)),
            (4, Impair),
            (10, Restore),
        ]);
        apply(
            &mut restored_right,
            event(1, 10 + offset, Inter(7)),
            illegal,
        );
    }
}

#[test]
fn impairment_preserves_entitlement_but_occupied_slots_are_never_freed() {
    let mut v = history(&[(0, Develop), (1, Designate), (2, Sell(7))]);
    let outstanding = v.rights.clone();
    apply(&mut v, event(1, 3, Impair), None);
    assert_eq!(v.rights, outstanding);
    assert_eq!(v.spaces[&space(1)].active_right, Some(RightId::mint(7)));
    apply(&mut v, event(1, 3, Inter(7)), Some(130));
    apply(&mut v, event(1, 4, Restore), None);
    apply(&mut v, event(1, 4, Inter(7)), None);
    for tick in [3, 4, 5] {
        apply(
            &mut v,
            event(1, tick, Cancel(7)),
            Some(if tick == 3 { 130 } else { 135 }),
        );
    }
    assert_eq!(v.spaces[&space(1)].occupied_slots.len(), 1);
    assert_eq!(v.rights[&RightId::mint(7)].used_slots, 1);
    apply(&mut v, event(1, 6, Sell(8)), Some(134));
}

#[test]
fn late_evidence_matches_a_stably_sorted_independent_calendar() {
    let mut entries = vec![
        (1, 0, Develop),
        (1, 3, Designate),
        (1, 9, Sell(7)),
        (1, 15, Cancel(7)),
        (1, 9, Impair),
        (1, 11, Restore),
        (1, 15, Sell(8)),
        (1, 18, Inter(8)),
        (2, 0, Develop),
        (2, 1, Designate),
        (2, 1, Sell(9)),
    ];
    let mut observed = View::new();
    for &(id, tick, step) in &entries {
        apply(&mut observed, event(id, tick, step), None);
    }
    // Oracle orders the submitted facts without consulting the projection's clocks.
    entries.sort_by_key(|&(_, tick, _)| tick);
    let mut expected = View::new();
    for (id, tick, step) in entries {
        apply(&mut expected, event(id, tick, step), None);
    }
    assert_eq!(observed, expected);
    assert_eq!(observed.state_digest_v5(), expected.state_digest_v5());
    assert_eq!(observed.rights[&RightId::mint(7)].issued_at, at(9));
    assert_eq!(
        observed.rights[&RightId::mint(7)].cancelled_at,
        Some(at(15))
    );
    assert_eq!(observed.rights[&RightId::mint(8)].used_slots, 1);
    assert_eq!(
        observed.spaces[&space(2)].active_right,
        Some(RightId::mint(9))
    );
    apply(&mut observed, event(1, 8, Impair), Some(130));
    apply(&mut observed, event(2, 23, Sell(7)), Some(134));
    let mut earlier = history(&[(0, Develop), (1, Designate), (2, Sell(1))]);
    let later = history(&[(0, Develop), (1, Designate), (3, Sell(1))]);
    assert_eq!(earlier.state_digest_v4(), later.state_digest_v4());
    assert_ne!(earlier.state_digest_v5(), later.state_digest_v5());
    assert_eq!(
        earlier.cell_state_digest_v5(RegisterCellKind::Case),
        earlier.cell_state_digest_v4(RegisterCellKind::Case)
    );
    apply(&mut earlier, event(1, 1, Impair), Some(130));
}

fn deposit(tick: i64, n: u64) -> RegisterPayload {
    RegisterPayload::Trust(TrustEvent::RecordDeposit {
        trust: TrustId::mint(9),
        source_contract: None,
        source_right: Some(RightId::mint(n)),
        amount: PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), 750)).unwrap(),
        edition: EditionId::mint("SIM-CARE").unwrap(),
        computed_digest: Digest32::blake3(b"sim care deposit"),
        at: at(tick),
    })
}

#[test]
fn deposits_use_the_cited_interval_and_retroactive_cancellation_cannot_orphan_them() {
    let mut v = history(&[(0, Develop), (1, Designate), (10, Sell(7))]);
    apply(
        &mut v,
        RegisterPayload::Trust(TrustEvent::EstablishTrust {
            trust: TrustId::mint(9),
            kind: TrustKindTag::PerpetualCare,
            site: SiteId::mint(1),
            edition: EditionId::mint("SIM-CARE").unwrap(),
            trustee_role: RoleId::mint("sim_trustee").unwrap(),
            currency: FaUnitRef::usd(),
            at: at(0),
        }),
        None,
    );
    apply(&mut v, deposit(9, 7), Some(140));
    apply(&mut v, deposit(10, 8), Some(140));
    apply(&mut v, deposit(10, 7), None);
    apply(&mut v, deposit(13, 7), None);
    apply(&mut v, deposit(11, 7), None);
    apply(&mut v, event(1, 12, Cancel(7)), Some(130));
    apply(&mut v, event(1, 13, Cancel(7)), None);
    apply(&mut v, event(1, 13, Sell(8)), None);
    let expired = &v.rights[&RightId::mint(7)];
    assert!(expired.effective_at(at(12)));
    assert!(!expired.effective_at(at(13)));
    assert!(!expired.effective_at(at(9)));
    apply(&mut v, deposit(12, 7), None);
    apply(&mut v, deposit(13, 7), Some(140));
    apply(&mut v, deposit(14, 7), Some(140));
    apply(&mut v, deposit(12, 8), Some(140));
    apply(&mut v, deposit(13, 8), None);
    let account = &v.trusts[&TrustId::mint(9)];
    assert_eq!(account.principal_minor, 3750);
    assert_eq!(account.latest_right_deposit[&RightId::mint(7)], at(13));
    assert_eq!(account.latest_right_deposit[&RightId::mint(8)], at(13));
}
