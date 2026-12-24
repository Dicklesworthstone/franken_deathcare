//! Fixed public Sim observations for the WP-13 harness and the never-shipped
//! lab. Both compile this test input. Neither accepts externally supplied
//! register writes or claims that an act reference is an M1 sealer proof.

use fdcare_core::ids::{
    CaseId, CohortKey, ContractId, CustodyLegId, Digest32, DiscrepancyId, EditionId, OccurrenceId,
    OperatorId, PriceListDigest, RemainsUnitId, ResourceId, RightId, RoleId, SectionId, SiteId,
    SpaceId, TagDigest, TenantDecedentKey, TenantPartyKey, TrustId,
};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::time::DcInstant;
use fdcare_world::registers::{
    CaseChannel, CaseEpisodeStatus, CaseEvent, ContractEvent, CustodyEvent, CustodyLocation,
    DiscrepancyKind, LineageEventId, NoopRegisterTraceSink, ProviderCaseId, RegisterPayload as P,
    RemainsForm, SimMaturityEvidence, SpaceEvent, TrustEvent, TrustKindTag,
    WorldRegisterProjection,
};

type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;

fn nonce(n: u64) -> [u8; 32] {
    let mut nonce = [0; 32];
    nonce[..8].copy_from_slice(&SEED.to_le_bytes());
    nonce[8..16].copy_from_slice(&n.to_le_bytes());
    nonce
}

fn decedent_key(n: u64) -> TenantDecedentKey {
    TenantDecedentKey::derive_from_salt_and_nonce(&[0x13; 32], &nonce(n))
}

fn party_key(n: u64) -> TenantPartyKey {
    TenantPartyKey::derive_from_salt_and_nonce(&[0x23; 32], &nonce(n))
}

fn unit_tag(n: u64) -> TagDigest {
    TagDigest::from_digest(Digest32::blake3(
        &[b"WP13".as_slice(), &SEED.to_le_bytes(), &n.to_le_bytes()].concat(),
    ))
}

fn sim_role(slug: &str) -> RoleId {
    RoleId::mint(slug).expect("scripted Sim role")
}

fn usd_positive(cents: i128) -> PositiveMoney {
    PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), cents))
        .expect("scripted positive USD amount")
}

/// Order and multiplicity matter, including for the rejected proposals.
pub fn input_id(payloads: &[P]) -> String {
    let mut bytes = b"WP13-RESTART-INPUTS\0".to_vec();
    for p in payloads {
        p.digest().encode_canonical(&mut bytes);
    }
    Digest32::blake3(&bytes).to_hex()
}

// Use source identities even in build-worker checkouts without git metadata.
// Cross-check the actual lab and verification build before accepting a result.
pub fn sources() -> &'static [(&'static str, &'static [u8])] {
    macro_rules! sources {
        ($($path:literal),+) => {
            &[$(($path, include_bytes!(concat!("../../../../", $path)))),+]
        };
    }
    sources!(
        "crates/fdcare-world/tests/support/register_restart.rs",
        "crates/fdcare-world/src/registers.rs",
        "crates/fdcare-world/src/registers/funding.rs",
        "crates/fdcare-ledger/src/ledger.rs",
        "crates/fdcare-ledger/src/registers.rs",
        "crates/fdcare-ledger/src/replay.rs",
        "crates/fdcare-ledger/src/replay/certified.rs",
        "crates/fdcare-runtime/src/filesystem.rs",
        "crates/fdcare-runtime/lab/main.rs",
        "crates/fdcare-runtime/lab/register_restart.rs",
        "crates/fdcare-runtime/lab/m0_reads_custody.rs",
        "registries/kernels.toml",
        "registries/lifts.toml"
    )
}

pub fn revision() -> String {
    let mut bytes = b"WP13-RESTART-SOURCES\0".to_vec();
    for (path, src) in sources() {
        bytes.extend_from_slice(path.as_bytes());
        bytes.push(0);
        Digest32::blake3(src).encode_canonical(&mut bytes);
    }
    Digest32::blake3(&bytes).to_hex()
}

pub const SEED: u64 = 185;
pub const BASE: i64 = 1_796_083_200;
pub const SITE: u64 = 10;
pub const ACCOUNT: u64 = 900;
pub const CONTRACT: u64 = 501;
pub const RIGHT: u64 = 7001;
pub const COHORT: &str = "2026Q1-65_74-F-TRUST";
pub const DEFECTS: [(&str, u16, u8); 6] = [
    ("holder", 120, 3),
    ("overdue", 122, 3),
    ("cohort", 175, 7),
    ("match", 179, 3),
    ("right", 140, 3),
    ("draw", 142, 3),
];

pub fn at(hour: i64) -> DcInstant {
    DcInstant::from_micros((BASE + hour * 3600) * 1_000_000)
}

pub fn case(n: u64) -> ProviderCaseId {
    ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(n))
}

pub fn grave() -> SpaceId {
    SpaceId::new(SiteId::mint(SITE), SectionId::mint(2), 14)
}

fn location(n: u64, refrigerated: bool) -> CustodyLocation {
    CustodyLocation {
        site: SiteId::mint(SITE),
        bay: ResourceId::mint(n),
        refrigerated,
    }
}

pub struct History {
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
        let act = |tag: &[u8], n: u64| {
            Digest32::blake3(&[tag, &SEED.to_le_bytes(), &n.to_le_bytes()].concat())
        };
        let unit = RemainsUnitId::mint(101);
        let tag = unit_tag(101);
        let space = grave();
        let mut prefix = Vec::new();
        for n in 1..=3 {
            prefix.push(P::Case(CaseEvent::OpenEpisode {
                provider_case: case(n),
                site,
                decedent: decedent_key(n),
                channel: CaseChannel::AtNeed,
                authorizing_role: sim_role("authorizing_agent"),
                opened_at: at(0),
            }));
        }
        prefix.extend([
            P::Space(SpaceEvent::DevelopSpace {
                space,
                capacity: 1,
                project_id: 185,
                at: at(0),
            }),
            P::Space(SpaceEvent::DesignateSaleable {
                space,
                act_ref: act(b"saleable", 1),
                at: at(1),
            }),
            P::Trust(TrustEvent::EstablishTrust {
                trust,
                kind: TrustKindTag::PerpetualCare,
                site,
                edition: edition.clone(),
                trustee_role: sim_role("trustee"),
                currency: FaUnitRef::usd(),
                at: at(0),
            }),
            P::Trust(TrustEvent::RecordIncomeOrGain {
                trust,
                signed_amount: Money::from_minor(FaUnitRef::usd(), 4_000),
                flow_source_digest: act(b"care-income", 1),
                at: at(2),
            }),
            P::Custody(CustodyEvent::RegisterCoolerCapacity {
                site,
                rated_bays: 4,
                at: at(0),
            }),
        ]);
        for n in 1..=3 {
            prefix.push(P::Custody(CustodyEvent::IntakeUnit {
                event_id: LineageEventId::mint(n),
                unit: RemainsUnitId::mint(100 + n),
                provider_case: case(n),
                decedent: decedent_key(n),
                form: RemainsForm::Body,
                tag: unit_tag(100 + n),
                location: location(n, n == 2),
                holder: sim_role("intake"),
                destination_digest: None,
                stage1_act_ref: act(b"intake", n),
                at: at(0),
            }));
        }
        for (id, start, from, to) in [
            (1, 1, "intake", "transport"),
            (3, 3, "transport", "director"),
        ] {
            let occurrence = OccurrenceId::mint(id);
            prefix.extend([
                P::Custody(CustodyEvent::RecordGiveLeg {
                    leg_id: CustodyLegId::mint(id),
                    occurrence,
                    unit,
                    tag,
                    from_holder: sim_role(from),
                    to_holder: sim_role(to),
                    from_location: location(1, false),
                    at: at(start),
                    countersign_by: at(start + 1),
                }),
                P::Custody(CustodyEvent::RecordReceiveLeg {
                    leg_id: CustodyLegId::mint(id + 1),
                    occurrence,
                    unit,
                    tag,
                    receiver_holder: sim_role(to),
                    to_location: location(1, false),
                    at: at(start + 1),
                }),
            ]);
        }
        let decedent = decedent_key(1);
        let beneficiary = party_key(2);
        let purchaser = party_key(1);
        let provider_case = case(1);
        let occurrence = OccurrenceId::mint(10);
        let act_ref = act(b"performed-match", 1);
        let release_act_ref = act(b"interment", 1);
        // Canonical cross-cell order: case, space, contract, trust, custody.
        let settle = vec![
            P::Case(CaseEvent::UpdateStatus {
                provider_case,
                status: CaseEpisodeStatus::DispositionScheduled,
                recorded_at: at(5),
            }),
            P::Space(SpaceEvent::IssueRight {
                right,
                space,
                holder: purchaser,
                contract: Some(contract),
                slots: 1,
                act_ref: act(b"sale", 1),
                at: at(3),
            }),
            P::Space(SpaceEvent::RecordInterment {
                right,
                space,
                unit,
                provider_case,
                slot_index: 0,
                stage2_tag: tag,
                release_act_ref,
                at: at(7),
            }),
            P::Contract(ContractEvent::ExecuteContract {
                contract,
                operator: OperatorId::mint(1),
                purchaser,
                beneficiary,
                edition: edition.clone(),
                price_list: PriceListDigest::from_digest(act(b"gpl", 1)),
                contract_total: usd_positive(500_000),
                cohort: CohortKey::mint(COHORT)?,
                act_ref: act(b"contract", 1),
                at: at(1),
            }),
            P::Contract(ContractEvent::RecordPayment {
                contract,
                payment_id: 1,
                amount: usd_positive(500_000),
                at: at(2),
                deposit_due_at: at(24 * 30 + 2),
            }),
            P::Contract(ContractEvent::ObserveSimMaturity(SimMaturityEvidence {
                contract,
                beneficiary,
                provider_case,
                decedent,
                occurrence,
                evidence_ref: act(b"match", 1),
                act_ref,
                performed_at: at(4),
            })),
            P::Contract(ContractEvent::RecordMaturityMatch {
                contract,
                provider_case,
                decedent,
                occurrence,
                attested_act_ref: Some(act_ref),
                at: at(5),
            }),
            P::Trust(TrustEvent::RecordDeposit {
                trust,
                source_contract: Some(contract),
                source_right: Some(right),
                amount: usd_positive(125_000),
                edition,
                computed_digest: act(b"observed-care-deposit", 1),
                at: at(6),
            }),
            P::Trust(TrustEvent::RecordDistribution {
                trust,
                amount: usd_positive(2_500),
                act_ref: act(b"distribution", 1),
                at: at(7),
            }),
            P::Custody(CustodyEvent::MoveStorage {
                unit,
                tag,
                holder: sim_role("director"),
                to_location: location(1, true),
                holding_limit_hours: 24,
                at: at(5),
            }),
            P::Custody(CustodyEvent::RecordStage2Identity {
                unit,
                tag,
                act_ref: act(b"stage2", 1),
                at: at(6),
            }),
            P::Custody(CustodyEvent::InterUnit {
                unit,
                space,
                tag,
                holding_limit_hours: 24,
                release_act_ref,
                at: at(7),
            }),
        ];
        // A physical recovery of unit 103 is retained even though the same
        // delay would have refused a proposed move of 101 above.
        let discrepancy_id = DiscrepancyId::mint(185);
        let unit = RemainsUnitId::mint(103);
        let recovery = vec![
            P::Custody(CustodyEvent::OpenDiscrepancy {
                discrepancy_id,
                unit,
                kind: DiscrepancyKind::RestoreGap,
                at: at(23),
            }),
            P::Custody(CustodyEvent::CloseDiscrepancy {
                discrepancy_id,
                unit,
                restored_holder: None,
                restored_location: Some(location(4, true)),
                act_ref: act(b"observed-recovery", 3),
                at: at(25),
            }),
        ];
        Ok(Self {
            prefix,
            settle,
            recovery,
        })
    }

    /// Independently apply the clean observations, in declared cell order,
    /// without reading either journal or using a frozen summary.
    pub fn projected(&self, decisions: usize) -> ResultOf<WorldRegisterProjection> {
        let batches = [&self.prefix, &self.settle, &self.recovery];
        let mut state = WorldRegisterProjection::new();
        for batch in batches.get(..decisions).ok_or("unknown Sim cut")? {
            for event in batch.iter() {
                state.apply_payload(event, &mut NoopRegisterTraceSink)?;
            }
        }
        Ok(state)
    }

    pub fn change(&self, defect: &str) -> ResultOf<Vec<P>> {
        let mut events = self.settle.clone();
        for event in &mut events {
            match (defect, event) {
                ("holder", P::Custody(CustodyEvent::MoveStorage { at: when, .. })) => *when = at(3),
                // Shorten just this move’s deadline. Delaying the move would also put it after interment.
                (
                    "overdue",
                    P::Custody(CustodyEvent::MoveStorage {
                        holding_limit_hours,
                        ..
                    }),
                ) => *holding_limit_hours = 4,
                ("cohort", P::Contract(ContractEvent::ExecuteContract { cohort, .. })) => {
                    *cohort = CohortKey::mint("2026Q1-65_74-F-TRUST-private")?
                }
                ("match", P::Contract(ContractEvent::RecordMaturityMatch { occurrence, .. })) => {
                    *occurrence = OccurrenceId::mint(11)
                }
                ("right", P::Trust(TrustEvent::RecordDeposit { source_right, .. })) => {
                    *source_right = Some(RightId::mint(RIGHT + 1))
                }
                ("draw", P::Trust(TrustEvent::RecordDistribution { amount, .. })) => {
                    *amount = usd_positive(4_001)
                }
                ("conflict", P::Trust(TrustEvent::RecordDeposit { amount, .. })) => {
                    *amount = usd_positive(125_001)
                }
                _ => {}
            }
        }
        if self
            .settle
            .iter()
            .zip(&events)
            .filter(|(a, b)| a != b)
            .count()
            != 1
        {
            return Err("restart counterexample must change just one event".into());
        }
        Ok(events)
    }
}
