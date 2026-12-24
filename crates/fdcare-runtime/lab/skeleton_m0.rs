//! `fdcare-lab --skeleton-m0-run <dir> <registries>`: Walking Skeleton v0 on stubs in a sealed
//! Sim world under explicitly Synthetic law (`BD-226`, plan §39.1, §35.6, `WP-38`).
//!
//! Crosses all eight architectural stages end-to-end before downstream formats freeze:
//! 1. **First call** (`stub`): opens a synthetic case episode (`CELL-CASE`) via
//!    `RegisterLedgerEngine`.
//! 2. **Reservation** (`stub`): registers cooler bay capacity (`CELL-CUST`) and computes exact
//!    Erlang-B blocking (`fdcare_world::ops::queues::erlang_b`, `KA-DC-1`) for the site.
//! 3. **Modeled human act** (`stub`, sealer stand-in, never an agent path): mints deterministic
//!    modeled human-act references through a local `HumanActModelStandIn` and validates all 41
//!    Appendix J reserved acts (`registries/reserved_acts.toml`, 0 agent action classes).
//! 4. **Custody movement** (`real`): commits intake, bilateral Give + Receive custody transfer,
//!    and refrigerated storage move into `CELL-CUST` while exercising `BilateralCustodyLedger`
//!    and `KA-DC-8` / `F-DC-1` custody conservation (`CUSTODY_HARM_MARGIN == 0`, residual `0`).
//! 5. **Service completion** (`stub`): records Stage-2 identity verification, releases remains
//!    to disposition citing Stage 3's modeled human act, closes the case episode, and re-verifies
//!    zero-margin custody conservation.
//! 6. **Cash and obligation event** (`stub`): evaluates `US-TX-PRENEED-2026-SYNTH` (`Synthetic`
//!    law, `kat_dc_08_query`) through `fdcare_law::evaluate_tx_preneed`, commits exact `i128`
//!    minor-unit contract execution, payment, trust establishment, and trust deposit into
//!    `CELL-CONTRACT` and `CELL-TRUST`.
//! 7. **Immutable replay** (`real`): snapshots a dependency-closed anchor across `CELL-OPJ` and
//!    the five register cells, mints an `FMT-CERT-1` replay certificate across all three
//!    `LEDGER_PROJECTION_KERNEL_IDS` (`DeterminismClass::Exact`), stores it in CAS, and verifies
//!    in-memory register projection equality.
//! 8. **Receipt** (`real`): records `stages.txt` (stage digests, `impl_kind`, certificate digest,
//!    and `demonstration=true`, `replaces_machinery_gate=false`, `consumer_facing_bytes=0`) for
//!    downstream verification by the real `fdcare` CLI inside `e2e:skeleton-m0`.
//!
//! No personal data, no network I/O, no consumer-facing bytes, no real-world facts claimed.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use fdcare_core::acts::ReservedActRegistry;
use fdcare_core::ids::{
    CaseId, CohortKey, ContractId, CustodyLegId, Digest32, EditionId, OccurrenceId, OperatorId,
    PriceListDigest, RemainsUnitId, ResourceId, RoleId, SiteId, TagDigest, TenantDecedentKey,
    TenantId, TenantPartyKey, TrustId, WorldKind,
};
use fdcare_core::kernelctl::{KernelCtl, KernelRegistry, NeverCancelProbe, PhiloxKey, WorkBudget};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::registry::Milestone;
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_law::{
    NullLawTraceSink, TxPreneedEvaluation, build_tx_synthetic_preneed_edition_from_registry,
    evaluate_tx_preneed, kat_dc_08_query,
};
use fdcare_ledger::cert::{GitRev, SeedPlanId, TargetTriple, ToolchainId};
use fdcare_ledger::ledger::{CellId, CellMacKey, LedgerReader, NoopTraceSink, OperationId, RecordTime};
use fdcare_ledger::registers::RegisterLedgerEngine;
use fdcare_ledger::replay::certified::{
    LEDGER_PROJECTION_KERNEL_IDS, ReplayBuild, replay_and_certify, store_replay_certificate,
};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};
use fdcare_world::custody::{
    BilateralCustodyLedger, BilateralLegPair, CUSTODY_HARM_MARGIN, GiveLegEvidence,
    NoopCustodyTraceSink, ReceiveLegEvidence,
};
use fdcare_world::ops::queues::{OfferedLoad, erlang_b};
use fdcare_world::registers::{
    CaseChannel, CaseEpisodeStatus, CaseEvent, ContractEvent, CustodyEvent, CustodyLocation,
    DEFAULT_HOLDING_CLOCK_LIMIT_HOURS, LineageEventId, NoopRegisterTraceSink, ProviderCaseId,
    RegisterCellKind, RegisterPayload, RemainsForm, TrustEvent, TrustKindTag, WorldRegisterProjection,
};

/// Catalog world provisioned for `e2e:skeleton-m0`.
pub const WORLD: &str = "sim:W-skel-m0";
/// Synthetic operator tenant (never a person).
pub const TENANT: &str = "operator-skel-m0";
/// Register epoch for `CELL-OPJ` and the five register cells.
const EPOCH: u64 = 1;
/// Deterministic operation seed for `OperationId::from_seed_and_step`.
const OPERATION_SEED: u64 = 226;

/// Cell keys provisioned for the Walking Skeleton v0 partition.
pub const KEYS: [(CellId, &str, u8); 6] = [
    (CellId::OperationJournal, "opj", 0x71),
    (CellId::Custody, "custody", 0x72),
    (CellId::Case, "case", 0x73),
    (CellId::Space, "space", 0x74),
    (CellId::Contract, "contract", 0x75),
    (CellId::Trust, "trust", 0x76),
];

/// Local Sim-only sealer `HumanActModel` stand-in (`BD-226`, §39.1).
///
/// Produces domain-separated digests standing in for modeled human acts inside the Sim walking
/// skeleton v0 stub stage. Never represents an agent action path and never bypasses `fdcare-authd`
/// or `fdcare-sealer` in Shadow/Real or M1+ machinery gates.
struct HumanActModelStandIn {
    world_tag: &'static str,
    seed: u64,
}

impl HumanActModelStandIn {
    const fn new(world_tag: &'static str, seed: u64) -> Self {
        Self { world_tag, seed }
    }

    fn model_performed_ref(&self, act_id: &str, subject: &str, at: DcInstant) -> Digest32 {
        let preimage = format!(
            "fdcare:sealer-human-act-model-standin:v0|{}|{}|{}|{}|{}",
            self.world_tag,
            self.seed,
            act_id,
            subject,
            at.as_micros()
        );
        Digest32::blake3(preimage.as_bytes())
    }
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Cell-key map matching `KEYS`.
pub fn cell_keys() -> BTreeMap<CellId, CellMacKey> {
    KEYS.iter()
        .map(|&(cell, _, byte)| (cell, CellMacKey::from_bytes([byte; 32])))
        .collect()
}

fn require_same_registers(
    replayed: &WorldRegisterProjection,
    expected: &WorldRegisterProjection,
) -> Result<(), String> {
    replayed
        .compare_state(expected)
        .map_err(|cell| format!("stage 7 register disagreement in {}", cell.canonical_id()))
}

/// Provision `dir`, run all eight Walking Skeleton v0 stages deterministically, and return a
/// one-line JSON summary (zero absolute paths, zero wall-clock timestamps, zero PII).
pub fn run_skeleton(dir: &Path, registries: &Path) -> Result<String, String> {
    if dir.join("ledger").exists() {
        return Err("walking skeleton partition already provisioned in this directory".into());
    }
    fs::create_dir_all(dir).map_err(err)?;

    let selector = WorldSelector::parse(WORLD).map_err(err)?;
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"bundle-skeleton-m0"))
            .map_err(err)?,
    ])
    .map_err(err)?;
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).map_err(err)?;
    let key_file: String = KEYS
        .iter()
        .map(|&(_, name, byte)| format!("{name} = \"{}\"\n", format!("{byte:02x}").repeat(32)))
        .collect();
    fs::write(dir.join("keys.toml"), key_file).map_err(err)?;

    let tenant = TenantId::mint(TENANT).map_err(err)?;
    let identity = StoreIdentity::new(selector.world().clone(), tenant.clone());
    let mut store =
        FilesystemStore::create(&dir.join("ledger"), identity.clone(), cell_keys()).map_err(err)?;
    let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant, EPOCH);
    let mut in_mem = WorldRegisterProjection::new();
    let mut comparison_input = WorldRegisterProjection::new();
    let mut swapped_input = None;
    let mut op_step: u64 = 0;

    let mut commit = |event: &RegisterPayload,
                      at: DcInstant,
                      store: &mut FilesystemStore|
     -> Result<Digest32, String> {
        let op_id = OperationId::from_seed_and_step(OPERATION_SEED, op_step);
        op_step += 1;
        engine
            .commit_event(
                store,
                op_id,
                event,
                RecordTime::new(at.as_micros(), "skeleton_m0_clock", 0).map_err(err)?,
                &mut NoopTraceSink,
            )
            .map_err(err)?;
        in_mem
            .apply_payload(event, &mut NoopRegisterTraceSink)
            .map_err(err)?;
        // A second valid fold changes one input excluded from the historical
        // read summary. Never submit that alternative to the store.
        let mut other = event.clone();
        if let RegisterPayload::Trust(TrustEvent::EstablishTrust { trustee_role, .. }) = &mut other
        {
            *trustee_role = RoleId::mint("alternate-trustee").map_err(err)?;
            swapped_input = Some(other.digest());
        }
        comparison_input
            .apply_canonical_bytes(
                other.cell_kind(),
                &other.to_canonical_bytes(),
                &mut NoopRegisterTraceSink,
            )
            .map_err(err)?;
        Ok(Digest32::blake3(&event.to_canonical_bytes()))
    };

    // Deterministic synthetic Sim clock anchored on 2026-12-01T00:00:00Z.
    let t0 = DcInstant::from_secs(1_796_083_200).map_err(err)?;
    let t_plus_hours = |h: i64| -> Result<DcInstant, String> {
        DcInstant::from_secs(1_796_083_200 + h * 3600).map_err(err)
    };

    let site = SiteId::mint(10);
    let provider_case = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(1001));
    let decedent = TenantDecedentKey::derive_from_salt_and_nonce(&[0x22; 32], &[0x61; 32]);
    let purchaser = TenantPartyKey::derive_from_salt_and_nonce(&[0x22; 32], &[0x62; 32]);
    let beneficiary = TenantPartyKey::derive_from_salt_and_nonce(&[0x22; 32], &[0x63; 32]);
    let removal_role = RoleId::mint("removal-tech").map_err(err)?;
    let director_role = RoleId::mint("director").map_err(err)?;
    let disposition_role = RoleId::mint("crematory-operator").map_err(err)?;
    let trustee_role = RoleId::mint("trustee").map_err(err)?;
    let unit = RemainsUnitId::mint(1001);
    let tag = TagDigest::from_digest(Digest32::blake3(b"skel-m0-unit-1001-tag"));
    let destination_digest = Digest32::blake3(b"skel-m0-disposition-retort-1");
    let ambient_loc = CustodyLocation {
        site,
        bay: ResourceId::mint(1),
        refrigerated: false,
    };
    let cooler_loc = CustodyLocation {
        site,
        bay: ResourceId::mint(2),
        refrigerated: true,
    };

    // ------------------------------------------------------------------------
    // Stage 1: First call (stub) — open synthetic case episode in CELL-CASE.
    // ------------------------------------------------------------------------
    let ev_first_call = RegisterPayload::Case(CaseEvent::OpenEpisode {
        provider_case,
        site,
        decedent,
        channel: CaseChannel::AtNeed,
        authorizing_role: director_role.clone(),
        opened_at: t0,
    });
    let stage1_digest = commit(&ev_first_call, t0, &mut store)?;

    // ------------------------------------------------------------------------
    // Stage 2: Reservation (stub) — register 4-bay cooler & exact Erlang-B check.
    // ------------------------------------------------------------------------
    let t_res = t_plus_hours(1)?;
    let rated_bays: u32 = 4;
    let ev_reserve = RegisterPayload::Custody(CustodyEvent::RegisterCoolerCapacity {
        site,
        rated_bays,
        at: t_res,
    });
    let ev_reserve_digest = commit(&ev_reserve, t_res, &mut store)?;
    let offered = OfferedLoad::from_ratio(1, 2).map_err(err)?;
    let blocking = erlang_b(offered, rated_bays);
    if blocking.value() >= 0.01 {
        return Err(format!(
            "unexpected Erlang-B blocking {} for load=0.5 slots={rated_bays}",
            blocking.value()
        ));
    }
    let blocking_bps = (blocking.value() * 10_000.0).round() as u64;
    let stage2_digest = Digest32::blake3(
        format!("{}:{rated_bays}:{blocking_bps}", ev_reserve_digest.to_hex()).as_bytes(),
    );

    // ------------------------------------------------------------------------
    // Stage 3: Modeled human act (stub via sealer stand-in; never an agent path).
    // ------------------------------------------------------------------------
    let reserved_acts_toml =
        fs::read_to_string(registries.join("reserved_acts.toml")).map_err(err)?;
    let interlocks_toml = fs::read_to_string(registries.join("interlocks.toml")).map_err(err)?;
    let reserved_reg =
        ReservedActRegistry::from_toml(&reserved_acts_toml, &interlocks_toml).map_err(err)?;
    reserved_reg
        .validate_m0()
        .map_err(|errs| format!("reserved_acts validation failed: {} errors", errs.len()))?;
    let unique_reserved_acts: std::collections::BTreeSet<&str> =
        reserved_reg.rows().iter().map(|r| r.id.as_str()).collect();
    if unique_reserved_acts.len() != 41 {
        return Err(format!(
            "expected 41 unique reserved acts, found {}",
            unique_reserved_acts.len()
        ));
    }

    let t_act = t_plus_hours(2)?;
    let human_model = HumanActModelStandIn::new(WORLD, OPERATION_SEED);
    let act_case_accepted = human_model.model_performed_ref("CaseAccepted", "C-1-1001", t_act);
    let act_stage1_id = human_model.model_performed_ref("IdentityVerified", "U-1001:stage1", t_act);
    let act_stage2_id =
        human_model.model_performed_ref("IdentityVerified", "U-1001:stage2", t_plus_hours(5)?);
    let act_release =
        human_model.model_performed_ref("DispositionReleased", "U-1001", t_plus_hours(6)?);
    let act_contract =
        human_model.model_performed_ref("ContractExecuted", "K-22601", t_plus_hours(7)?);
    let stage3_digest = Digest32::blake3(
        format!(
            "{}:{}:{}:{}:{}",
            act_case_accepted.to_hex(),
            act_stage1_id.to_hex(),
            act_stage2_id.to_hex(),
            act_release.to_hex(),
            act_contract.to_hex()
        )
        .as_bytes(),
    );

    // ------------------------------------------------------------------------
    // Stage 4: Custody movement (real) — intake + two-leg transfer + refrigeration
    //          + zero-margin KA-DC-8 / F-DC-1 conservation audit.
    // ------------------------------------------------------------------------
    let t_intake = t_plus_hours(3)?;
    let t_give = t_plus_hours(4)?;
    let t_receive = DcInstant::from_secs(1_796_083_200 + 4 * 3600 + 1800).map_err(err)?;
    let t_deadline = t_plus_hours(5)?;
    let t_move = t_plus_hours(5)?;
    let occ_transfer = OccurrenceId::mint(2261);

    let ev_intake = RegisterPayload::Custody(CustodyEvent::IntakeUnit {
        event_id: LineageEventId::mint(22601),
        unit,
        provider_case,
        decedent,
        form: RemainsForm::Body,
        tag,
        location: ambient_loc,
        holder: removal_role.clone(),
        destination_digest: Some(destination_digest),
        stage1_act_ref: act_stage1_id,
        at: t_intake,
    });
    let d_intake = commit(&ev_intake, t_intake, &mut store)?;

    let ev_give = RegisterPayload::Custody(CustodyEvent::RecordGiveLeg {
        leg_id: CustodyLegId::mint(22611),
        occurrence: occ_transfer,
        unit,
        from_holder: removal_role.clone(),
        to_holder: director_role.clone(),
        tag,
        from_location: ambient_loc,
        countersign_by: t_deadline,
        at: t_give,
    });
    let d_give = commit(&ev_give, t_give, &mut store)?;

    let ev_receive = RegisterPayload::Custody(CustodyEvent::RecordReceiveLeg {
        leg_id: CustodyLegId::mint(22612),
        occurrence: occ_transfer,
        unit,
        receiver_holder: director_role.clone(),
        tag,
        to_location: cooler_loc,
        at: t_receive,
    });
    let d_receive = commit(&ev_receive, t_receive, &mut store)?;

    let ev_move = RegisterPayload::Custody(CustodyEvent::MoveStorage {
        unit,
        holder: director_role.clone(),
        tag,
        to_location: cooler_loc,
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        at: t_move,
    });
    let d_move = commit(&ev_move, t_move, &mut store)?;

    // Mirror through the real BilateralCustodyLedger kernel & KA-DC-8 zero-margin audit.
    let mut custody_kernel = BilateralCustodyLedger::new();
    custody_kernel
        .intake_unit(
            unit,
            decedent,
            provider_case,
            RemainsForm::Body,
            tag,
            removal_role.clone(),
            ambient_loc,
            t_intake,
            &mut NoopCustodyTraceSink,
        )
        .map_err(err)?;
    let give_ev = GiveLegEvidence::new_signed(
        unit,
        occ_transfer,
        removal_role,
        director_role.clone(),
        tag,
        ambient_loc,
        t_give,
        t_deadline,
    );
    let receive_ev = ReceiveLegEvidence::new_signed(
        unit,
        occ_transfer,
        give_ev.from_role.clone(),
        director_role.clone(),
        tag,
        cooler_loc,
        t_receive,
        give_ev.leg_digest,
    );
    let leg_pair = BilateralLegPair::pair(give_ev, receive_ev).map_err(err)?;
    custody_kernel
        .apply_two_leg_transfer(leg_pair, &mut NoopCustodyTraceSink)
        .map_err(err)?;
    let conservation_mid = custody_kernel
        .audit_conservation(site, None, &mut NoopCustodyTraceSink)
        .map_err(|f| f.to_string())?;
    if conservation_mid.residual != 0 || CUSTODY_HARM_MARGIN != 0 {
        return Err("non-zero custody conservation residual in stage 4".into());
    }
    let stage4_digest = Digest32::blake3(
        format!(
            "{}:{}:{}:{}:active={}:residual={}",
            d_intake.to_hex(),
            d_give.to_hex(),
            d_receive.to_hex(),
            d_move.to_hex(),
            conservation_mid.active_units,
            conservation_mid.residual
        )
        .as_bytes(),
    );

    // ------------------------------------------------------------------------
    // Stage 5: Service completion (stub) — Stage-2 identity + release + case close.
    // ------------------------------------------------------------------------
    let t_stage2 = t_plus_hours(5)?;
    let t_release = t_plus_hours(6)?;
    let ev_stage2 = RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
        unit,
        tag,
        act_ref: act_stage2_id,
        at: t_stage2,
    });
    let d_stage2 = commit(&ev_stage2, t_stage2, &mut store)?;

    let ev_release = RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
        unit,
        tag,
        to_role: disposition_role.clone(),
        destination_digest,
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        release_act_ref: act_release,
        at: t_release,
    });
    let d_release = commit(&ev_release, t_release, &mut store)?;

    let ev_close = RegisterPayload::Case(CaseEvent::UpdateStatus {
        provider_case,
        status: CaseEpisodeStatus::Closed,
        recorded_at: t_release,
    });
    let d_close = commit(&ev_close, t_release, &mut store)?;

    custody_kernel
        .release_unit(
            unit,
            tag,
            disposition_role,
            destination_digest,
            t_release,
            &mut NoopCustodyTraceSink,
        )
        .map_err(err)?;
    let conservation_end = custody_kernel
        .audit_conservation(site, None, &mut NoopCustodyTraceSink)
        .map_err(|f| f.to_string())?;
    if conservation_end.residual != 0 || conservation_end.active_units != 0 {
        return Err("custody conservation failed after stage 5 release".into());
    }
    let stage5_digest = Digest32::blake3(
        format!(
            "{}:{}:{}:released={}:residual={}",
            d_stage2.to_hex(),
            d_release.to_hex(),
            d_close.to_hex(),
            conservation_end.released,
            conservation_end.residual
        )
        .as_bytes(),
    );

    // ------------------------------------------------------------------------
    // Stage 6: Cash and obligation event (stub) — Synthetic US-TX preneed kernel
    //          + exact i128 minor-unit Contract & Trust register events.
    // ------------------------------------------------------------------------
    let registry = KernelRegistry::from_toml(
        &fs::read_to_string(registries.join("kernels.toml")).map_err(err)?,
        &fs::read_to_string(registries.join("lifts.toml")).map_err(err)?,
        Milestone::M0,
    )
    .map_err(err)?;
    let tx_edition = build_tx_synthetic_preneed_edition_from_registry(&registry).map_err(err)?;
    let tx_kernel = registry
        .lookup(fdcare_law::TX_PRENEED_KERNEL_ID)
        .map_err(err)?;
    let probe = NeverCancelProbe;
    let mut ctl = KernelCtl::new(
        tx_kernel,
        PhiloxKey::from_sealer_bytes([0x26; 32]),
        t_plus_hours(7)?,
        WorkBudget::new(1_000),
        &probe,
    );
    let tx_eval = evaluate_tx_preneed(
        &tx_edition,
        selector.world(),
        &kat_dc_08_query(CivilDate::new(2026, 12, 1).map_err(err)?),
        &mut ctl,
        &mut NullLawTraceSink,
    )
    .map_err(err)?;
    let computed = match tx_eval {
        TxPreneedEvaluation::Computed(c) => c,
        TxPreneedEvaluation::Indeterminate { reason, .. } => {
            return Err(format!("expected Computed Synthetic TX preneed in Sim, got {reason:?}"));
        }
    };
    if computed.verification_label != "Synthetic" {
        return Err(format!(
            "expected Synthetic law_class in M0 walking skeleton, got {}",
            computed.verification_label
        ));
    }

    let t_fin = t_plus_hours(7)?;
    let contract_id = ContractId::mint(22601);
    let trust_id = TrustId::mint(22601);
    let edition_id = EditionId::mint(tx_edition.id.as_str()).map_err(err)?;
    let contract_total =
        PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), computed.contract_price.mantissa()))
            .ok_or("contract total must be positive")?;
    let deposit_money = PositiveMoney::new(Money::from_minor(
        FaUnitRef::usd(),
        computed.total_deposited.mantissa(),
    ))
    .ok_or("trust deposit must be positive")?;

    let ev_contract = RegisterPayload::Contract(ContractEvent::ExecuteContract {
        contract: contract_id,
        operator: OperatorId::mint(1),
        purchaser,
        beneficiary,
        edition: edition_id.clone(),
        price_list: PriceListDigest::from_digest(Digest32::blake3(b"skel-m0-gpl-v0")),
        contract_total: contract_total.clone(),
        cohort: CohortKey::mint("age-70-79-v2026-preneed").map_err(err)?,
        act_ref: act_contract,
        at: t_fin,
    });
    let d_contract = commit(&ev_contract, t_fin, &mut store)?;

    let ev_payment = RegisterPayload::Contract(ContractEvent::RecordPayment {
        contract: contract_id,
        payment_id: 1,
        amount: contract_total,
        deposit_due_at: t_plus_hours(7 + 24 * 30)?,
        at: t_fin,
    });
    let d_payment = commit(&ev_payment, t_fin, &mut store)?;

    let ev_trust_est = RegisterPayload::Trust(TrustEvent::EstablishTrust {
        trust: trust_id,
        kind: TrustKindTag::PreneedFuneral,
        site,
        edition: edition_id.clone(),
        trustee_role,
        currency: FaUnitRef::usd(),
        at: t_fin,
    });
    let d_trust_est = commit(&ev_trust_est, t_fin, &mut store)?;

    let ev_trust_dep = RegisterPayload::Trust(TrustEvent::RecordDeposit {
        trust: trust_id,
        source_contract: Some(contract_id),
        source_right: None,
        amount: deposit_money,
        edition: edition_id,
        computed_digest: computed.output_digest,
        at: t_fin,
    });
    let d_trust_dep = commit(&ev_trust_dep, t_fin, &mut store)?;

    let stage6_digest = Digest32::blake3(
        format!(
            "{}:{}:{}:{}:{}",
            d_contract.to_hex(),
            d_payment.to_hex(),
            d_trust_est.to_hex(),
            d_trust_dep.to_hex(),
            computed.output_digest.to_hex()
        )
        .as_bytes(),
    );

    // ------------------------------------------------------------------------
    // Stage 7: Immutable replay (real) — closed anchor + certified replay + CAS.
    // ------------------------------------------------------------------------
    let written = store.register_projection(&mut NoopTraceSink).map_err(err)?;
    require_same_registers(&written.state, &in_mem)?;
    drop(store);
    let mut store = FilesystemStore::open_read_write(&dir.join("ledger"), identity, cell_keys())
        .map_err(err)?;
    let view = store.register_projection(&mut NoopTraceSink).map_err(err)?;
    require_same_registers(&view.state, &in_mem)?;
    let swapped_input = swapped_input.ok_or("missing alternate establishment")?.to_hex();
    let original_input = ev_trust_est.digest().to_hex();
    let rejected = view
        .state
        .compare_state(&comparison_input)
        .err()
        .ok_or("stage 7 accepted the alternate trust terms")?;
    if original_input == swapped_input
        || comparison_input.total_applied() != view.state.total_applied()
        || comparison_input.state_digest() != view.state.state_digest()
        || rejected != RegisterCellKind::Trust
    {
        return Err("stage 7 failed to distinguish the alternate trust terms".into());
    }
    let rejected_cell = rejected.canonical_id();
    let revision = Digest32::blake3(include_bytes!("skeleton_m0.rs")).to_hex();
    let all_cells: Vec<CellId> = KEYS.iter().map(|&(cell, _, _)| cell).collect();
    let anchor = LedgerReader::new(WorldKind::Sim)
        .snapshot_closed_anchor(&mut store, &all_cells, &mut NoopTraceSink)
        .map_err(err)?;
    if written.high_water_mark != anchor
        || view.high_water_mark != anchor
        || written.output_digest != view.output_digest
    {
        return Err("stage 7 ledger changed across restart".into());
    }
    let build = ReplayBuild {
        code_rev: GitRev::parse("fixture-unrecorded").map_err(err)?,
        toolchain: ToolchainId::parse("nightly-2026-08-31").map_err(err)?,
        target: TargetTriple::parse("fixture-unrecorded").map_err(err)?,
        seed_plan: SeedPlanId::parse("no-draws").map_err(err)?,
    };
    let (replayed, certificate, anchor_bytes) = replay_and_certify(
        &mut store,
        WorldKind::Sim,
        &anchor,
        &LEDGER_PROJECTION_KERNEL_IDS,
        &registry,
        &build,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let cert_digest =
        store_replay_certificate(&mut store, WorldKind::Sim, &certificate, &anchor_bytes)
            .map_err(err)?;
    let register_state_digest = view.state.state_digest();
    let stage7_digest = Digest32::blake3(
        format!(
            "{}:{}:{}",
            cert_digest.to_hex(),
            replayed.combined_digest.to_hex(),
            register_state_digest.to_hex()
        )
        .as_bytes(),
    );
    drop(store);

    // ------------------------------------------------------------------------
    // Stage 8: Receipt metadata written for xtask CLI verification & audit.
    // ------------------------------------------------------------------------
    let stage8_digest = Digest32::blake3(
        format!(
            "{}:{}:{}:{}:{}:{}:{}",
            stage1_digest.to_hex(),
            stage2_digest.to_hex(),
            stage3_digest.to_hex(),
            stage4_digest.to_hex(),
            stage5_digest.to_hex(),
            stage6_digest.to_hex(),
            stage7_digest.to_hex(),
        )
        .as_bytes(),
    );
    let stages_txt = format!(
        "world={WORLD}\n\
         law_class=Synthetic\n\
         edition_id={}\n\
         demonstration=true\n\
         replaces_machinery_gate=false\n\
         consumer_facing_bytes=0\n\
         reserved_acts_validated={}\n\
         blocking_bps={blocking_bps}\n\
         tx_deposited_minor={}\n\
         tx_refund_minor={}\n\
         committed_events={op_step}\n\
         replayed_records={}\n\
         conservation_residual=0\n\
         custody_harm_margin={CUSTODY_HARM_MARGIN}\n\
         cert_digest={}\n\
         replay_output_digest={}\n\
         register_state_digest={}\n\
         comparison=full\n\
         comparison_revision={revision}\n\
         rejected_cell={rejected_cell}\n\
         original_input={original_input}\n\
         swapped_input={swapped_input}\n\
         stage1_digest={}\n\
         stage2_digest={}\n\
         stage3_digest={}\n\
         stage4_digest={}\n\
         stage5_digest={}\n\
         stage6_digest={}\n\
         stage7_digest={}\n\
         stage8_digest={}\n",
        tx_edition.id.as_str(),
        unique_reserved_acts.len(),
        computed.total_deposited.mantissa(),
        computed.refund.mantissa(),
        replayed.replayed_records,
        cert_digest.to_hex(),
        replayed.combined_digest.to_hex(),
        register_state_digest.to_hex(),
        stage1_digest.to_hex(),
        stage2_digest.to_hex(),
        stage3_digest.to_hex(),
        stage4_digest.to_hex(),
        stage5_digest.to_hex(),
        stage6_digest.to_hex(),
        stage7_digest.to_hex(),
        stage8_digest.to_hex(),
    );
    fs::write(dir.join("stages.txt"), stages_txt).map_err(err)?;

    Ok(format!(
        "{{\"ok\":true,\"phase\":\"seed-and-run\",\"provenance\":\"Sim\",\"world\":\"{WORLD}\",\"demonstration\":true,\"replaces_machinery_gate\":false,\"law_class\":\"Synthetic\",\"consumer_facing_bytes\":0,\"stages\":8,\"stub_stages\":5,\"real_stages\":3,\"committed_events\":{op_step},\"replayed_records\":{},\"conservation_residual\":0,\"custody_harm_margin\":{CUSTODY_HARM_MARGIN},\"cert_digest\":\"{}\",\"replay_output_digest\":\"{}\",\"register_state_digest\":\"{}\",\"stage8_digest\":\"{}\"}}",
        replayed.replayed_records,
        cert_digest.to_hex(),
        replayed.combined_digest.to_hex(),
        register_state_digest.to_hex(),
        stage8_digest.to_hex(),
    ))
}

/// Entry point for `--skeleton-m0-run <dir> <registries>`; returns the process exit code.
pub fn run(args: &[String]) -> i32 {
    let [dir, registries] = args else {
        eprintln!("Usage: fdcare-lab --skeleton-m0-run <dir> <registries-dir>");
        return 2;
    };
    match run_skeleton(Path::new(dir), Path::new(registries)) {
        Ok(summary) => {
            println!("{summary}");
            0
        }
        Err(e) => {
            eprintln!("skeleton-m0 run failed: {e}");
            5
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walking_skeleton_v0_runs_deterministically_and_replays_bit_identically() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let stamp = format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let dir_a = root
            .join("target/test-tmp")
            .join(format!("lab-skeleton-m0-a-{stamp}"));
        let dir_b = root
            .join("target/test-tmp")
            .join(format!("lab-skeleton-m0-b-{stamp}"));
        let sum_a = run_skeleton(&dir_a, &root.join("registries"))
            .unwrap_or_else(|e| panic!("run_skeleton a: {e}"));
        let sum_b = run_skeleton(&dir_b, &root.join("registries"))
            .unwrap_or_else(|e| panic!("run_skeleton b: {e}"));
        assert_eq!(sum_a, sum_b, "walking skeleton v0 must be bit-identical across runs");
        assert!(sum_a.contains("\"demonstration\":true"), "{sum_a}");
        assert!(sum_a.contains("\"replaces_machinery_gate\":false"), "{sum_a}");
        assert!(sum_a.contains("\"law_class\":\"Synthetic\""), "{sum_a}");
        assert!(sum_a.contains("\"consumer_facing_bytes\":0"), "{sum_a}");
        assert!(sum_a.contains("\"conservation_residual\":0"), "{sum_a}");
        assert_eq!(
            fs::read_to_string(dir_a.join("stages.txt")).unwrap(),
            fs::read_to_string(dir_b.join("stages.txt")).unwrap(),
            "stages.txt must be byte-identical across runs"
        );
        let selector = WorldSelector::parse(WORLD).unwrap();
        let identity = StoreIdentity::new(selector.world().clone(), TenantId::mint(TENANT).unwrap());
        let read = |dir: &Path| {
            let mut store = FilesystemStore::open_read_only(
                &dir.join("ledger"), identity.clone(), cell_keys(),
            ).unwrap();
            store.register_projection(&mut NoopTraceSink).unwrap()
        };
        let before = read(&dir_a);
        let mut alternate = read(&dir_b);
        assert_eq!(before.high_water_mark, alternate.high_water_mark);
        require_same_registers(&before.state, &alternate.state).unwrap();
        alternate.state.trusts.get_mut(&TrustId::mint(22601)).unwrap().trustee_role =
            RoleId::mint("private-synthetic-role").unwrap();
        assert_eq!(before.state.state_digest(), alternate.state.state_digest());
        assert_eq!(
            require_same_registers(&before.state, &alternate.state).unwrap_err(),
            "stage 7 register disagreement in CELL-TRUST"
        );
        let after = read(&dir_a);
        assert_eq!(before.high_water_mark, after.high_water_mark);
        assert_eq!(before.state, after.state);
        assert_eq!(before.state, read(&dir_b).state);
        assert!(
            run_skeleton(&dir_a, &root.join("registries")).is_err(),
            "second run in same directory must refuse"
        );
        assert_eq!(run(&["only-one".to_owned()]), 2);
    }
}
