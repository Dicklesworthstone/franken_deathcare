//! `company night` provisions a small practice company and commits one night of its work through the
//! project's register engine. `company move <id>` opens that company and attempts one more thing.
//! Both print one JSON object per line. The website writes the sentences; this file has the events.
//!
//! Every event is validated by `RegisterLedgerEngine` against the state it replays from the ledger,
//! and a refused move writes nothing. All people here are opaque keys derived from fixed bytes.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use fdcare_core::ids::{
    CaseId, CohortKey, ContractId, CustodyLegId, Digest32, DiscrepancyId, EditionId, ObjectionId,
    OccurrenceId, OperatorId, PriceListDigest, RemainsUnitId, ResourceId, RightId, RoleId, SectionId,
    SiteId, SpaceId, TagDigest, TenantDecedentKey, TenantId, TenantPartyKey, TrustId, WorldKind,
};
use fdcare_core::kernelctl::{KernelCtl, KernelRegistry, NeverCancelProbe, PhiloxKey, WorkBudget};
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::registry::Milestone;
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_law::{
    NullLawTraceSink, TxPreneedComputation, TxPreneedEvaluation,
    build_tx_synthetic_preneed_edition_from_registry, evaluate_tx_preneed, kat_dc_08_query,
};
use fdcare_ledger::cert::{GitRev, SeedPlanId, TargetTriple, ToolchainId};
use fdcare_ledger::ledger::{
    CellId, CellMacKey, LedgerReader, NoopTraceSink, OperationId, RecordTime,
};
use fdcare_ledger::registers::{RegisterLedgerEngine, RegisterLedgerError};
use fdcare_ledger::replay::certified::{
    LEDGER_PROJECTION_KERNEL_IDS, ReplayBuild, replay_and_certify, store_replay_certificate,
};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};
use fdcare_world::registers::{
    CaseChannel, CaseEvent, ContractEvent, CustodyEvent, CustodyLocation,
    DEFAULT_HOLDING_CLOCK_LIMIT_HOURS, DiscrepancyKind, LineageEventId, ProviderCaseId,
    RegisterPayload, RemainsForm, SpaceEvent, TrustEvent, TrustKindTag,
};

const WORLD: &str = "sim:W-night";
const TENANT: &str = "operator-night";
const EPOCH: u64 = 1;
const SEED: u64 = 1201;
/// 6 p.m. Central on 1 December 2026.
const SIX_PM: i64 = 1_796_169_600;
/// 6 a.m. the next morning, when the visitor takes over.
const SIX_AM: i64 = 12 * 60;

const KEYS: [(CellId, &str, u8); 6] = [
    (CellId::OperationJournal, "opj", 0x31),
    (CellId::Custody, "custody", 0x32),
    (CellId::Case, "case", 0x33),
    (CellId::Space, "space", 0x34),
    (CellId::Contract, "contract", 0x35),
    (CellId::Trust, "trust", 0x36),
];

type Out<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn at(minutes: i64) -> Out<DcInstant> {
    DcInstant::from_secs(SIX_PM + minutes * 60).map_err(err)
}

fn usd(cents: i128) -> Out<PositiveMoney> {
    PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), cents))
        .ok_or_else(|| "amount must be positive".to_owned())
}

fn role(slug: &str) -> Out<RoleId> {
    RoleId::mint(slug).map_err(err)
}

/// A reference to something a person did. Only a digest reaches the ledger.
fn act(name: &str) -> Digest32 {
    Digest32::blake3(format!("company-night|act|{name}").as_bytes())
}

fn tag(case: u64) -> TagDigest {
    TagDigest::from_digest(Digest32::blake3(format!("company-night|tag|{case}").as_bytes()))
}

fn destination(case: u64) -> Digest32 {
    Digest32::blake3(format!("company-night|destination|{case}").as_bytes())
}

fn salted(case: u64) -> [u8; 32] {
    Digest32::blake3(format!("company-night|person|{case}").as_bytes()).into_bytes()
}

fn decedent(case: u64) -> TenantDecedentKey {
    TenantDecedentKey::derive_from_salt_and_nonce(&[0x1d; 32], &salted(case))
}

fn party(n: u64) -> TenantPartyKey {
    TenantPartyKey::derive_from_salt_and_nonce(&[0x1d; 32], &salted(n))
}

fn episode(case: u64) -> ProviderCaseId {
    ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(case))
}

/// The care center, which has the cooler.
const CARE: u64 = 10;

fn place(site: u64, bay: u64, refrigerated: bool) -> CustodyLocation {
    CustodyLocation {
        site: SiteId::mint(site),
        bay: ResourceId::mint(bay),
        refrigerated,
    }
}

fn cooler(bay: u64) -> CustodyLocation {
    place(CARE, bay, true)
}

fn receiving() -> CustodyLocation {
    place(CARE, 90, false)
}

/// One grave in the company's cemetery.
fn grave() -> SpaceId {
    SpaceId::new(SiteId::mint(20), SectionId::mint(3), 214)
}

struct Company {
    store: FilesystemStore,
    engine: RegisterLedgerEngine,
    step: u64,
}

fn identity() -> Out<StoreIdentity> {
    let selector = WorldSelector::parse(WORLD).map_err(err)?;
    Ok(StoreIdentity::new(
        selector.world().clone(),
        TenantId::mint(TENANT).map_err(err)?,
    ))
}

fn keys() -> BTreeMap<CellId, CellMacKey> {
    KEYS.iter()
        .map(|&(cell, _, byte)| (cell, CellMacKey::from_bytes([byte; 32])))
        .collect()
}

fn engine() -> Out<RegisterLedgerEngine> {
    Ok(RegisterLedgerEngine::new(
        WorldKind::Sim,
        TenantId::mint(TENANT).map_err(err)?,
        EPOCH,
    ))
}

impl Company {
    fn create(dir: &Path) -> Out<Self> {
        let selector = WorldSelector::parse(WORLD).map_err(err)?;
        let bundle = Digest32::blake3(b"company-night");
        let catalog = WorldCatalog::new(vec![
            WorldDescriptor::new(selector, bundle).map_err(err)?,
        ])
        .map_err(err)?;
        fs::create_dir_all(dir).map_err(err)?;
        fs::write(dir.join("catalog.toml"), catalog.to_toml()).map_err(err)?;
        let key_file: String = KEYS
            .iter()
            .map(|&(_, name, byte)| format!("{name} = \"{}\"\n", format!("{byte:02x}").repeat(32)))
            .collect();
        fs::write(dir.join("keys.toml"), key_file).map_err(err)?;
        Ok(Self {
            store: FilesystemStore::create(&dir.join("ledger"), identity()?, keys()).map_err(err)?,
            engine: engine()?,
            step: 0,
        })
    }

    fn open(dir: &Path) -> Out<Self> {
        let mut store = FilesystemStore::open_read_write(&dir.join("ledger"), identity()?, keys())
            .map_err(err)?;
        let step = store
            .register_projection(&mut NoopTraceSink)
            .map_err(err)?
            .state
            .total_applied();
        Ok(Self {
            store,
            engine: engine()?,
            step,
        })
    }

    /// Submits one event. `Ok(Err(_))` is a refusal by the engine; nothing was written.
    fn submit(
        &mut self,
        minutes: i64,
        event: &RegisterPayload,
    ) -> Out<Result<Digest32, RegisterLedgerError>> {
        let op = OperationId::from_seed_and_step(SEED, self.step);
        let recorded =
            RecordTime::new(at(minutes)?.as_micros(), "company_night_clock", 0).map_err(err)?;
        let outcome = self
            .engine
            .commit_event(&mut self.store, op, event, recorded, &mut NoopTraceSink);
        Ok(match outcome {
            Ok(_) => {
                self.step += 1;
                Ok(Digest32::blake3(&event.to_canonical_bytes()))
            }
            Err(refusal) => Err(refusal),
        })
    }
}

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn report(id: &str, minutes: i64, event: &RegisterPayload, result: &Result<Digest32, RegisterLedgerError>) {
    let cell = event.cell_kind();
    let bytes = event.to_canonical_bytes().len();
    let outcome = match result {
        Ok(digest) => format!("\"ok\":true,\"digest\":\"{digest}\""),
        Err(refusal) => format!(
            "\"ok\":false,\"code\":{},\"exit\":{},\"detail\":{}",
            refusal.code(),
            refusal.exit_code(),
            quoted(&refusal.to_string())
        ),
    };
    println!(
        "{{\"id\":{},\"at\":{},\"cell\":{},\"bytes\":{bytes},{outcome}}}",
        quoted(id),
        SIX_PM + minutes * 60,
        quoted(&cell.to_string()),
    );
}

fn first_call(case: u64, home: u64, minutes: i64) -> Out<RegisterPayload> {
    Ok(RegisterPayload::Case(CaseEvent::OpenEpisode {
        provider_case: episode(case),
        site: SiteId::mint(home),
        decedent: decedent(case),
        channel: CaseChannel::AtNeed,
        authorizing_role: role("director")?,
        opened_at: at(minutes)?,
    }))
}

fn intake(case: u64, minutes: i64) -> Out<RegisterPayload> {
    Ok(RegisterPayload::Custody(CustodyEvent::IntakeUnit {
        event_id: LineageEventId::mint(case),
        unit: RemainsUnitId::mint(case),
        provider_case: episode(case),
        decedent: decedent(case),
        form: RemainsForm::Body,
        tag: tag(case),
        location: receiving(),
        holder: role("removal-tech")?,
        destination_digest: Some(destination(case)),
        stage1_act_ref: act(&format!("identity-1|{case}")),
        at: at(minutes)?,
    }))
}

fn give(case: u64, minutes: i64) -> Out<RegisterPayload> {
    Ok(RegisterPayload::Custody(CustodyEvent::RecordGiveLeg {
        leg_id: CustodyLegId::mint(case * 10),
        occurrence: OccurrenceId::mint(case),
        unit: RemainsUnitId::mint(case),
        from_holder: role("removal-tech")?,
        to_holder: role("night-attendant")?,
        tag: tag(case),
        from_location: receiving(),
        countersign_by: at(minutes + 30)?,
        at: at(minutes)?,
    }))
}

fn receive(case: u64, to: CustodyLocation, minutes: i64) -> Out<RegisterPayload> {
    Ok(RegisterPayload::Custody(CustodyEvent::RecordReceiveLeg {
        leg_id: CustodyLegId::mint(case * 10 + 1),
        occurrence: OccurrenceId::mint(case),
        unit: RemainsUnitId::mint(case),
        receiver_holder: role("night-attendant")?,
        tag: tag(case),
        to_location: to,
        at: at(minutes)?,
    }))
}

fn second_check(case: u64, minutes: i64) -> Out<RegisterPayload> {
    Ok(RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
        unit: RemainsUnitId::mint(case),
        tag: tag(case),
        act_ref: act(&format!("identity-2|{case}")),
        at: at(minutes)?,
    }))
}

fn authorize(case: u64, minutes: i64) -> Out<RegisterPayload> {
    Ok(RegisterPayload::Custody(CustodyEvent::RecordAuthorization {
        provider_case: episode(case),
        unit: RemainsUnitId::mint(case),
        scope_digest: act(&format!("authorization|{case}")),
        at: at(minutes)?,
    }))
}

fn release(case: u64, tag_of: u64, destination_of: u64, minutes: i64) -> Out<RegisterPayload> {
    Ok(RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
        unit: RemainsUnitId::mint(case),
        tag: tag(tag_of),
        to_role: role("crematory-operator")?,
        destination_digest: destination(destination_of),
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        release_act_ref: act(&format!("release|{case}")),
        at: at(minutes)?,
    }))
}

fn refrigerate(case: u64, bay: u64, minutes: i64) -> Out<RegisterPayload> {
    Ok(RegisterPayload::Custody(CustodyEvent::MoveStorage {
        unit: RemainsUnitId::mint(case),
        holder: role("night-attendant")?,
        tag: tag(case),
        to_location: cooler(bay),
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        at: at(minutes)?,
    }))
}

fn grave_right(right: u64, holder: u64, minutes: i64) -> Out<RegisterPayload> {
    Ok(RegisterPayload::Space(SpaceEvent::IssueRight {
        right: RightId::mint(right),
        space: grave(),
        holder: party(holder),
        contract: None,
        slots: 1,
        act_ref: act(&format!("right|{right}")),
        at: at(minutes)?,
    }))
}

/// What a Texas-style preneed contract owes its trust, from the project's own law kernel.
fn preneed() -> Out<Box<TxPreneedComputation>> {
    let registry = KernelRegistry::from_toml(
        include_str!("../../../../registries/kernels.toml"),
        include_str!("../../../../registries/lifts.toml"),
        Milestone::M0,
    )
    .map_err(err)?;
    let edition = build_tx_synthetic_preneed_edition_from_registry(&registry).map_err(err)?;
    let mut ctl = KernelCtl::new(
        registry
            .lookup(fdcare_law::TX_PRENEED_KERNEL_ID)
            .map_err(err)?,
        PhiloxKey::from_sealer_bytes([0; 32]),
        at(0)?,
        WorkBudget::new(1_000),
        &NeverCancelProbe,
    );
    let world = WorldSelector::parse(WORLD).map_err(err)?;
    let query = kat_dc_08_query(CivilDate::new(2026, 12, 1).map_err(err)?);
    match evaluate_tx_preneed(&edition, world.world(), &query, &mut ctl, &mut NullLawTraceSink)
        .map_err(err)?
    {
        TxPreneedEvaluation::Computed(computed) => Ok(computed),
        TxPreneedEvaluation::Indeterminate { reason, .. } => Err(format!("{reason:?}")),
    }
}

/// The night, in order: an id the website has words for, minutes after 6 p.m., and the event.
fn night() -> Out<Vec<(&'static str, i64, RegisterPayload)>> {
    let owed = preneed()?;
    let edition = EditionId::mint(owed.edition_id.as_str()).map_err(err)?;
    let price = usd(owed.contract_price.mantissa())?;
    let trustee = || role("trustee");
    let care_fund = TrustEvent::EstablishTrust {
        trust: TrustId::mint(900),
        kind: TrustKindTag::PerpetualCare,
        site: SiteId::mint(20),
        edition: edition.clone(),
        trustee_role: trustee()?,
        currency: FaUnitRef::usd(),
        at: at(10)?,
    };
    // Existing balance at the start of this night, independent of the
    // first grave sale (right 7001) fourteen minutes later.
    let opening = care_fund
        .opening_care_principal(usd(41_200_000)?, at(11)?)
        .map_err(err)?;
    let mut log = vec![
        (
            "cooler",
            0,
            RegisterPayload::Custody(CustodyEvent::RegisterCoolerCapacity {
                site: SiteId::mint(CARE),
                rated_bays: 3,
                at: at(0)?,
            }),
        ),
        (
            "contract",
            5,
            RegisterPayload::Contract(ContractEvent::ExecuteContract {
                contract: ContractId::mint(501),
                operator: OperatorId::mint(1),
                purchaser: party(1),
                beneficiary: party(2),
                edition: edition.clone(),
                price_list: PriceListDigest::from_digest(Digest32::blake3(b"company-night|gpl")),
                contract_total: price.clone(),
                cohort: CohortKey::mint("age-70-79-v2026-preneed").map_err(err)?,
                act_ref: act("contract|501"),
                at: at(5)?,
            }),
        ),
        (
            "payment",
            6,
            RegisterPayload::Contract(ContractEvent::RecordPayment {
                contract: ContractId::mint(501),
                payment_id: 1,
                amount: price,
                deposit_due_at: at(6 + 30 * 24 * 60)?,
                at: at(6)?,
            }),
        ),
        (
            "trust",
            8,
            RegisterPayload::Trust(TrustEvent::EstablishTrust {
                trust: TrustId::mint(501),
                kind: TrustKindTag::PreneedFuneral,
                site: SiteId::mint(11),
                edition: edition.clone(),
                trustee_role: trustee()?,
                currency: FaUnitRef::usd(),
                at: at(8)?,
            }),
        ),
        (
            "deposit",
            9,
            RegisterPayload::Trust(TrustEvent::RecordDeposit {
                trust: TrustId::mint(501),
                source_contract: Some(ContractId::mint(501)),
                source_right: None,
                amount: usd(owed.total_deposited.mantissa())?,
                edition,
                computed_digest: owed.output_digest,
                at: at(9)?,
            }),
        ),
        ("care-fund", 10, RegisterPayload::Trust(care_fund)),
        ("care-principal", 11, RegisterPayload::Trust(opening)),
        (
            "care-income",
            12,
            RegisterPayload::Trust(TrustEvent::RecordIncomeOrGain {
                trust: TrustId::mint(900),
                signed_amount: Money::from_minor(FaUnitRef::usd(), 1_860_000),
                flow_source_digest: Digest32::blake3(b"company-night|care-income"),
                at: at(12)?,
            }),
        ),
        (
            "grave",
            20,
            RegisterPayload::Space(SpaceEvent::DevelopSpace {
                space: grave(),
                capacity: 1,
                project_id: 3,
                at: at(20)?,
            }),
        ),
        (
            "grave-saleable",
            21,
            RegisterPayload::Space(SpaceEvent::DesignateSaleable {
                space: grave(),
                act_ref: act("saleable|214"),
                at: at(21)?,
            }),
        ),
        ("grave-sold", 25, grave_right(7001, 3, 25)?),
    ];
    // Case 1001 goes smoothly.
    log.push(("call-1001", 40, first_call(1001, 11, 40)?));
    log.push(("intake-1001", 95, intake(1001, 95)?));
    log.push(("give-1001", 110, give(1001, 110)?));
    log.push(("receive-1001", 113, receive(1001, cooler(1), 113)?));
    // Case 1002 has a relative who objects.
    log.push(("call-1002", 120, first_call(1002, 12, 120)?));
    log.push(("intake-1002", 175, intake(1002, 175)?));
    log.push(("give-1002", 190, give(1002, 190)?));
    log.push(("receive-1002", 194, receive(1002, cooler(2), 194)?));
    log.push(("authorize-1001", 250, authorize(1001, 250)?));
    log.push(("check-1002", 262, second_check(1002, 262)?));
    log.push((
        "objection-1002",
        305,
        RegisterPayload::Custody(CustodyEvent::OpenObjection {
            objection_id: ObjectionId::mint(41),
            provider_case: episode(1002),
            at: at(305)?,
        }),
    ));
    // Case 1003's wristband does not match.
    log.push(("call-1003", 180, first_call(1003, 13, 180)?));
    log.push(("intake-1003", 318, intake(1003, 318)?));
    log.push(("give-1003", 330, give(1003, 330)?));
    log.push(("receive-1003", 334, receive(1003, cooler(3), 334)?));
    log.push((
        "scan-1003",
        495,
        RegisterPayload::Custody(CustodyEvent::RecordObservation {
            unit: RemainsUnitId::mint(1003),
            observed_tag: tag(9003),
            observed_location: cooler(3),
            reading_digest: Digest32::blake3(b"company-night|reader|1003"),
            at: at(495)?,
        }),
    ));
    log.push((
        "mismatch-1003",
        496,
        RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(77),
            kind: DiscrepancyKind::IdentityMismatch,
            unit: RemainsUnitId::mint(1003),
            at: at(496)?,
        }),
    ));
    // Case 1004 arrives to a full cooler, and its 24 hours start.
    log.push(("call-1004", 340, first_call(1004, 12, 340)?));
    log.push(("intake-1004", 425, intake(1004, 425)?));
    log.push(("give-1004", 435, give(1004, 435)?));
    log.push(("receive-1004", 438, receive(1004, receiving(), 438)?));
    // Case 1005 is on the driver's side of a handoff nobody has countersigned.
    log.push(("call-1005", 590, first_call(1005, 11, 590)?));
    log.push(("intake-1005", 680, intake(1005, 680)?));
    log.push(("check-1001", 670, second_check(1001, 670)?));
    log.push(("give-1005", 705, give(1005, 705)?));
    log.sort_by_key(|&(_, minutes, _)| minutes);
    Ok(log)
}

/// The things a visitor can try at six in the morning.
fn attempt(id: &str) -> Out<(i64, RegisterPayload)> {
    let now = SIX_AM;
    Ok(match id {
        "release-1001" => (now, release(1001, 1001, 1001, now)?),
        "swap-1001" => (now, release(1001, 1002, 1001, now)?),
        "misdirect-1001" => (now, release(1001, 1001, 1002, now)?),
        "release-1002" => (now, release(1002, 1002, 1002, now)?),
        "release-1003" => (now, release(1003, 1003, 1003, now)?),
        "cool-1004" => (now, refrigerate(1004, 1, now)?),
        "late-1004" => {
            // Seven the next morning.
            let late = now + 25 * 60;
            (late, refrigerate(1004, 1, late)?)
        }
        "release-1005" => (now, release(1005, 1005, 1005, now)?),
        "countersign-1005" => (now, receive(1005, receiving(), now)?),
        "resell-grave" => (now, grave_right(7002, 4, now)?),
        "raid-care-fund" => (
            now,
            RegisterPayload::Trust(TrustEvent::RecordDistribution {
                trust: TrustId::mint(900),
                amount: usd(5_000_000)?,
                act_ref: act("care-fund-draw"),
                at: at(now)?,
            }),
        ),
        other => return Err(format!("no move named '{other}'")),
    })
}

fn run_night(dir: &Path) -> Out<()> {
    let mut company = Company::create(dir)?;
    for (id, minutes, event) in night()? {
        let result = company.submit(minutes, &event)?;
        report(id, minutes, &event, &result);
        if let Err(refusal) = result {
            return Err(format!("the night's own event '{id}' was refused: {refusal}"));
        }
    }
    certify(&mut company.store)
}

/// Seals the night: a certificate that names the ledger heads and what a replay of them must equal.
fn certify(store: &mut FilesystemStore) -> Out<()> {
    let cells: Vec<CellId> = KEYS.iter().map(|&(cell, _, _)| cell).collect();
    let anchor = LedgerReader::new(WorldKind::Sim)
        .snapshot_closed_anchor(store, &cells, &mut NoopTraceSink)
        .map_err(err)?;
    let registry = KernelRegistry::from_toml(
        include_str!("../../../../registries/kernels.toml"),
        include_str!("../../../../registries/lifts.toml"),
        Milestone::M0,
    )
    .map_err(err)?;
    let build = ReplayBuild {
        code_rev: GitRev::parse("fixture-unrecorded").map_err(err)?,
        toolchain: ToolchainId::parse("nightly-2026-08-31").map_err(err)?,
        target: TargetTriple::parse("fixture-unrecorded").map_err(err)?,
        seed_plan: SeedPlanId::parse("no-draws").map_err(err)?,
    };
    let (replayed, certificate, anchor_bytes) = replay_and_certify(
        store,
        WorldKind::Sim,
        &anchor,
        &LEDGER_PROJECTION_KERNEL_IDS,
        &registry,
        &build,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let digest = store_replay_certificate(store, WorldKind::Sim, &certificate, &anchor_bytes)
        .map_err(err)?;
    println!(
        "{{\"id\":\"certificate\",\"cert\":\"{digest}\",\"records\":{},\"output\":\"{}\"}}",
        replayed.replayed_records, replayed.combined_digest
    );
    Ok(())
}

fn run_move(dir: &Path, id: &str) -> Out<()> {
    let (minutes, event) = attempt(id)?;
    let mut company = Company::open(dir)?;
    let result = company.submit(minutes, &event)?;
    report(id, minutes, &event, &result);
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["night", dir] => run_night(Path::new(dir)),
        ["move", id, dir] => run_move(Path::new(dir), id),
        _ => Err("usage: company night <dir> | company move <id> <dir>".to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(5)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_ledger::ledger::Anchor;
    use fdcare_world::registers::{NoopRegisterTraceSink, WorldRegisterProjection};

    #[test]
    fn historical_openings_leave_the_practice_ledger_ready_for_one_corrected_credit() -> Out<()> {
        // Only use a directory this test created, even after a PID is reused.
        let mut run = 0_u64;
        let dir = loop {
            let path =
                std::env::temp_dir().join(format!("company-opening-{}-{run}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => break path,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => run += 1,
                Err(e) => return Err(err(e)),
            }
        };
        let mut company = Company::create(&dir)?;
        let events = night()?;
        let mut entries = events.iter();
        let (minute, opening) = loop {
            let (name, minute, payload) = entries.next().ok_or("missing care opening")?;
            if *name == "care-principal" {
                break (minute, payload);
            }
            company.submit(*minute, payload)?.map_err(err)?;
        };
        assert_eq!(*minute, 11);
        let step = company.step;
        let view = |c: &mut Company| c.store.register_projection(&mut NoopTraceSink).map_err(err);
        let before = view(&mut company)?;
        let care = TrustId::mint(900);
        assert_eq!(before.state.trusts[&care].principal_minor, 0);
        assert!(before.state.rights.is_empty());

        // The writer at 9dddd60 cited a later sale. At cce5f2b it supplied
        // a label that did not bind the account's establishment. Neither
        // historical record authorizes a new credit on this ledger.
        let mut legacy = opening.clone();
        for (right, marker) in [
            (Some(RightId::mint(7001)), "company-night|care-principal"),
            (None, "company-night|opening|900|USD|41200000|11"),
        ] {
            let RegisterPayload::Trust(TrustEvent::RecordDeposit {
                source_right,
                computed_digest,
                ..
            }) = &mut legacy
            else {
                return Err("expected the practice deposit".into());
            };
            *source_right = right;
            *computed_digest = Digest32::blake3(marker.as_bytes());
            let refusal = company
                .submit(*minute, &legacy)?
                .err()
                .ok_or("accepted a historical opening")?;
            assert_eq!((refusal.code(), refusal.exit_code()), (140, 3));
            assert_eq!(company.step, step);
            drop(company);
            company = Company::open(&dir)?;
            assert_eq!(company.step, step);
            assert_eq!(view(&mut company)?, before);
        }

        let posted_body = company.submit(*minute, opening)?.map_err(err)?;
        drop(company);
        let mut cold = Company::open(&dir)?;
        let credited = view(&mut cold)?;
        assert_eq!(cold.step, step + 1);
        assert_eq!(credited.state.trusts[&care].principal_minor, 41_200_000);
        let original = OperationId::from_seed_and_step(SEED, step);
        let recorded =
            RecordTime::new(at(*minute)?.as_micros(), "company_night_clock", 0).map_err(err)?;
        let retry = cold
            .engine
            .commit_event(
                &mut cold.store,
                original,
                opening,
                recorded,
                &mut NoopTraceSink,
            )
            .map_err(err)?;
        assert_eq!(retry.journal_entry.op, original);
        assert_eq!(retry.journal_entry.seq, step);
        let [posting] = retry.published_records.as_slice() else {
            return Err("expected exactly one published opening".into());
        };
        assert_eq!(posting.record.cell, CellId::Trust);
        assert_eq!(posting.record.body, posted_body);
        // The receipt covers this publication and its journal decision.
        // The full projection also retains the earlier cooler and contract.
        let receipt = Anchor(vec![
            (CellId::Trust, 3, posting.digest),
            (CellId::OperationJournal, step, retry.opj_record.digest),
        ]);
        assert_eq!(retry.closed_anchor, receipt);
        let mut full = before.high_water_mark.clone();
        assert_eq!(full.0.len(), 4);
        for (cell, seq, digest) in &mut full.0 {
            if let Some((next, value)) = receipt.hwm(*cell) {
                assert_eq!(next, *seq + 1);
                (*seq, *digest) = (next, value);
            }
        }
        assert_eq!(full, credited.high_water_mark);
        assert_eq!(full.to_anchor_ref().map_err(err)?, credited.anchor_ref);
        assert_eq!(view(&mut cold)?, credited);
        // A fresh operation is a second posting, even for identical bytes.
        let duplicate = cold
            .submit(*minute, opening)?
            .err()
            .ok_or("credited an opening twice")?;
        assert_eq!((duplicate.code(), duplicate.exit_code()), (140, 3));
        assert_eq!(cold.step, step + 1);
        drop(cold);
        assert_eq!(view(&mut Company::open(&dir)?)?, credited);
        Ok(())
    }

    #[test]
    fn opening_principal_is_present_before_the_first_grave_sale() -> Out<()> {
        let mut projection = WorldRegisterProjection::new();
        let mut typed = WorldRegisterProjection::new();
        let computed = preneed()?;
        assert_eq!(computed.total_deposited.mantissa(), 900_000);
        let mut saw_opening = false;
        for (name, minute, payload) in night()? {
            if name == "deposit" {
                assert!(matches!(&payload,
                    RegisterPayload::Trust(TrustEvent::RecordDeposit {
                        computed_digest, amount, source_contract: Some(id), ..
                    }) if *computed_digest == computed.output_digest
                        && amount.mantissa() == 900_000 && *id == ContractId::mint(501)
                ));
            }
            if name == "care-principal" {
                for (cents, time, right) in [
                    (41_200_001, 11, None),
                    (41_200_000, 12, None),
                    (41_200_000, 11, Some(RightId::mint(7001))),
                ] {
                    let mut changed = payload.clone();
                    if let RegisterPayload::Trust(TrustEvent::RecordDeposit {
                        amount, at: when, source_right, ..
                    }) = &mut changed
                    {
                        *amount = usd(cents)?;
                        *when = at(time)?;
                        *source_right = right;
                    }
                    let refusal = typed
                        .apply_payload(&changed, &mut NoopRegisterTraceSink)
                        .err()
                        .ok_or("unsubstantiated opening was accepted")?;
                    assert_eq!((refusal.code(), refusal.exit_code()), (140, 3));
                    assert_eq!(typed, projection);
                }
            }
            typed
                .apply_payload(&payload, &mut NoopRegisterTraceSink)
                .map_err(err)?;
            projection
                .apply_canonical_bytes(
                    payload.cell_kind(),
                    &payload.to_canonical_bytes(),
                    &mut NoopRegisterTraceSink,
                )
                .map_err(err)?;
            assert_eq!(typed, projection, "{name}");
            if name == "care-principal" {
                assert_eq!(minute, 11);
                assert!(projection.rights.is_empty());
                assert!(matches!(
                    payload,
                    RegisterPayload::Trust(TrustEvent::RecordDeposit {
                        source_right: None,
                        source_contract: None,
                        ..
                    })
                ));
                assert_eq!(
                    projection.trusts[&TrustId::mint(900)].principal_minor,
                    41_200_000
                );
                saw_opening = true;
            }
        }
        assert!(saw_opening);
        assert_eq!(projection.rights[&RightId::mint(7001)].issued_at, at(25)?);
        assert_eq!(
            projection.trusts[&TrustId::mint(900)].principal_minor,
            41_200_000
        );
        assert_eq!(
            projection.trusts[&TrustId::mint(900)].balance_minor(),
            43_060_000
        );
        assert_eq!(
            projection.trusts[&TrustId::mint(501)].balance_minor(),
            900_000
        );
        for (id, code) in [
            ("swap-1001", 121),
            ("misdirect-1001", 753),
            ("release-1002", 128),
            ("release-1003", 129),
            ("cool-1004", 123),
            ("late-1004", 122),
            ("release-1005", 126),
            ("resell-grave", 134),
            ("raid-care-fund", 142),
        ] {
            let (_, event) = attempt(id)?;
            let refusal = typed
                .apply_payload(&event, &mut NoopRegisterTraceSink)
                .err()
                .ok_or("invalid practice move accepted")?;
            assert_eq!(refusal.code(), code, "{id}");
            assert_eq!(typed, projection, "{id}");
        }
        Ok(())
    }
}
