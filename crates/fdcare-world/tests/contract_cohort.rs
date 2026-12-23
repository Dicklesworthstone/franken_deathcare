//! The generic identifier codec is deliberately broader than contract cohort admission.
#![forbid(unsafe_code)]

use fdcare_core::ids::{
    CohortKey, ContractId, Digest32, EditionId, MAX_ID_STR_LEN, OperatorId, PriceListDigest,
    TenantPartyKey,
};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::time::DcInstant;
use fdcare_world::registers::{
    ContractEvent, RegisterCellKind, RegisterPayload, VecRegisterTraceSink, WorldRegisterProjection,
};

const QUARTER: &str = "2026Q1-65_74-F-TRUST";
const CELL: RegisterCellKind = RegisterCellKind::Contract;

fn issue(cohort: &str) -> RegisterPayload {
    let party = |n| TenantPartyKey::derive_from_salt_and_nonce(&[19; 32], &[n; 32]);
    RegisterPayload::Contract(ContractEvent::ExecuteContract {
        contract: ContractId::mint(901),
        operator: OperatorId::mint(1),
        purchaser: party(1),
        beneficiary: party(2),
        edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
        price_list: PriceListDigest::from_digest(Digest32::blake3(b"cohort prices")),
        contract_total: PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), 10_000)).unwrap(),
        cohort: CohortKey::mint(cohort).unwrap(),
        act_ref: Digest32::blake3(b"sim aggregate issue"),
        at: DcInstant::from_micros(10),
    })
}

#[test]
fn accepted_series_are_lossless_in_both_input_paths() {
    for key in [
        QUARTER,
        "2026Q2-75_84-M-TRUST",
        "2025Q4-55_64-F-TRUST",
        "age-70-79-v2026-preneed",
        "age-80-89-v2027-preneed",
    ] {
        let payload = issue(key);
        let bytes = payload.to_canonical_bytes();
        assert_eq!(RegisterPayload::decode_canonical(&bytes).unwrap(), payload);
        let mut a = WorldRegisterProjection::new();
        let mut b = WorldRegisterProjection::new();
        let mut sink = VecRegisterTraceSink::default();
        let typed = a.apply_payload(&payload, &mut sink).unwrap();
        let encoded = b.apply_canonical_bytes(CELL, &bytes, &mut sink).unwrap();
        assert_eq!(typed, encoded);
        assert_eq!(a, b);
        assert_eq!(a.contracts[&ContractId::mint(901)].cohort.as_str(), key);
        assert_eq!(a.applied_for(CELL), 1);
    }
}

fn check_refusal(raw: &str, code: u16) {
    let event = issue(raw);
    let bytes = event.to_canonical_bytes();
    let mut state = WorldRegisterProjection::new();
    let mut sink = VecRegisterTraceSink::default();
    for err in [
        RegisterPayload::decode_canonical(&bytes).unwrap_err(),
        state.apply_payload(&event, &mut sink).unwrap_err(),
        state
            .apply_canonical_bytes(CELL, &bytes, &mut sink)
            .unwrap_err(),
    ] {
        assert_eq!((err.code(), err.exit_code()), (code, 7));
        assert!(!format!("{err:?} {err}").contains(raw));
    }
    assert_eq!(state, WorldRegisterProjection::new());
    assert_eq!(sink.events.len(), 2);
    for event in sink.events {
        assert_eq!((event.refusal_code, event.exit_code), (Some(code), Some(7)));
        assert!(!event.to_jsonl().contains(raw));
    }
    state
        .apply_payload(&issue(QUARTER), &mut VecRegisterTraceSink::default())
        .unwrap();
    assert_eq!(state.applied_for(CELL), 1);
}

#[test]
fn opaque_golden_does_not_grant_permission_to_use_an_arbitrary_dimension() {
    let opaque = CohortKey::mint("COHORT-2025-Q1").unwrap();
    assert_eq!(
        CohortKey::from_canonical_bytes(&opaque.to_canonical_bytes()).unwrap(),
        opaque
    );
    check_refusal(opaque.as_str(), 175);
}

#[test]
fn unregistered_dimensions_are_rejected_without_normalizing_or_echoing_them() {
    for raw in [
        "Zzsample Qqinvented",
        "2040-06-18",
        "20400618",
        "2026Q2-t3_tag",
        "2026Q1-65_74-F-TRUST-extra",
        "2026Q1-65_74-F-TRUST-",
        "2026Q1-65_74--TRUST",
        "2026Q1-65_74-F-INSURANCE",
        "2026Q1-65_74-F-trust",
        "2026Q1-65_74-FF-TRUST",
        "2026Q1-65_74-zip-TRUST",
        "2026Q1-65_74-F-TRUST ",
        " 2026Q1-65_74-F-TRUST",
        "2026Q1-65_74-F-\u{200b}TRUST",
        "２０２６Q1-65_74-F-TRUST",
        "2026Q1-65_74-F-TRUЅT",
        "2026Q1-65_74-F\u{a0}-TRUST",
        "2026Q0-65_74-F-TRUST",
        "2026Q5-65_74-F-TRUST",
        "0000Q1-65_74-F-TRUST",
        "2026Q02-65_74-F-TRUST",
        "2026Q1-65_65-F-TRUST",
        "2026Q1-74_65-F-TRUST",
        "2026Q1-66_75-F-TRUST",
        "2026Q1-95_04-F-TRUST",
        "2026Q1-65_104-F-TRUST",
        "2026Q1-+5_14-F-TRUST",
        "2026Q1-65__74-F-TRUST",
        "age-70-79-v2026-preneed-ZZ",
        "age-70-79-v2026-preneed-",
        "age-70-79-v2026-other",
        "age-71-80-v2026-preneed",
        "age-70-70-v2026-preneed",
        "age-60-59-v2026-preneed",
        "age-70-79-v2026-01-01-preneed",
        "age--79-v2026-preneed",
        "age-70-79-2026-preneed",
    ] {
        check_refusal(raw, 175);
    }
    check_refusal(&"Z".repeat(MAX_ID_STR_LEN), 175);
    for raw in [
        "FULL_NAME=ZZ",
        "2026Q1-65_74-F-TRUST-birth_date=xx",
        "tier3_synthetic",
    ] {
        check_refusal(raw, 215);
    }
}

#[test]
fn corrupt_or_oversized_cohort_fields_fail_closed_before_projection() {
    let clean = issue(QUARTER).to_canonical_bytes();
    let field = CohortKey::mint(QUARTER).unwrap().to_canonical_bytes();
    let offset = clean.windows(field.len()).position(|p| p == field).unwrap();
    for raw in [
        vec![],
        vec![0xff],
        vec![b'\t'],
        vec![0],
        vec![b'X'; MAX_ID_STR_LEN + 1],
    ] {
        let mut bytes = clean[..offset].to_vec();
        bytes.extend_from_slice(&u32::try_from(raw.len()).unwrap().to_le_bytes());
        bytes.extend_from_slice(&raw);
        bytes.extend_from_slice(&clean[offset + field.len()..]);
        let mut state = WorldRegisterProjection::new();
        let mut trace = VecRegisterTraceSink::default();
        let error = state
            .apply_canonical_bytes(CELL, &bytes, &mut trace)
            .unwrap_err();
        assert_eq!((error.code(), error.exit_code()), (175, 7));
        assert_eq!(state, WorldRegisterProjection::new());
        assert_eq!(trace.events[0].refusal_code, Some(175));
    }
}
