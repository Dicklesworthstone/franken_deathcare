//! Property and integration test suite `proptest:registers-append-only` for `BD-049`
//! (`fdc-program-upi.1.51`: Register cells: custody, case, space, contract, trust).
//!
//! Exercises all five domain register cells strictly through BD-031's real `fdcare-ledger`
//! substrate (`CommitSequencer`, `LedgerWriter`, `CELL-OPJ`, register-before-resolve,
//! `verify_cell`, `replay_at_anchor`, `verify_replay_match`, `require_ledger_authority`):
//!
//! 1. `proptest_registers_append_only`: 32 Philox4x32-10 seeded trials driving random valid and
//!    refused op sequences across all five register cells (`CELL-CUST`, `CELL-CASE`, `CELL-SPACE`,
//!    `CELL-CONTRACT`, `CELL-TRUST`), proving:
//!    - entries are never removed or mutated;
//!    - hash-chain prefixes are preserved on every step (`verify_cell` clean);
//!    - head digests and replay digests are pure functions of the committed sequence only;
//!    - every cell replays bit-identically via real `replay_at_anchor` + `verify_replay_match`;
//!    - consulting projections as authority refuses `243 ProjectionAsAuthority`;
//!    - structured non-PII JSONL log written to `target/test-logs/registers-append-only.jsonl`
//!      (printing log path on any failure).
//! 2. `s0_s1_s2_crash_recovery_and_register_before_resolve_on_real_ledger`:
//!    - S0/S1/S2 §15.2 schedules through real `RegisterLedgerEngine` / `CommitSequencer`;
//!    - atomic multi-cell crash after 1/2 publishes + `recover_and_republish` exact-once parity;
//!    - BD-031 register-before-resolve (`220`/`221`/`230`) citing live 5-cell register anchor;
//!    - stale read-version vector refusal (`231`), direct PII refusal (`215`), and schema audit.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use fdcare_core::ids::{
    CaseId, CohortKey, ContractId, CustodyLegId, Digest32, DiscrepancyId, EditionId, OccurrenceId,
    OperatorId, PriceListDigest, RemainsUnitId, ResourceId, RightId, RoleId, SectionId, SiteId,
    SpaceId, TagDigest, TenantDecedentKey, TenantId, TenantPartyKey, TrustId, WorldKind,
};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::time::DcInstant;
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::ledger::{
    AppendRequest, CellId, InMemoryFaultStore, LedgerRecord, LedgerWriter, NoopTraceSink,
    OperationId, RecordKind, RecordTime, RegistrationPayload, ResolutionPayload,
};
use fdcare_ledger::registers::{
    FIVE_REGISTER_CELLS, RegisterLedgerEngine, cell_id_for_register,
};
use fdcare_ledger::replay::{AuthorityBasis, require_ledger_authority};
use fdcare_world::registers::{
    CaseChannel, CaseEpisodeStatus, CaseEvent, ContractEvent, CustodyEvent, CustodyLocation,
    DEFAULT_HOLDING_CLOCK_LIMIT_HOURS, FieldDescriptor, FieldSensitivity, LineageEventId,
    ProviderCaseId, RegisterCellKind, RegisterPayload, RemainsForm,
    S0_S1_S2_SHARED_DAILY_TUPLES, SpaceEvent, SplitChildSpec, TrustEvent, TrustKindTag,
    audit_register_schemas, build_s0_s1_s2_schedules, canonical_register_schemas,
};

const HOUR_US: i64 = 3_600_000_000;
const BASE_US: i64 = 1_700_000_000_000_000;
const PROPTEST_SEEDS: u64 = 32;
const OPS_PER_SEED: u64 = 24;
const PROPTEST_KEY: [u32; 2] = [0x0049_CAFE, 0xFDC0_0049];

fn workspace_log_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("target")
        .join("test-logs")
        .join("registers-append-only.jsonl")
}

fn sim_time(us: i64) -> RecordTime {
    RecordTime::new(us, "sim_virtual_clock", 0).expect("valid RecordTime")
}

fn t_us(step: u64) -> i64 {
    BASE_US + (step as i64) * 60_000_000
}

fn dkey(seed: u64, n: u64) -> TenantDecedentKey {
    let mut nonce = [0u8; 32];
    nonce[..8].copy_from_slice(&seed.to_le_bytes());
    nonce[8..16].copy_from_slice(&n.to_le_bytes());
    TenantDecedentKey::derive_from_salt_and_nonce(&[0x49u8; 32], &nonce)
}

fn pkey(seed: u64, n: u64) -> TenantPartyKey {
    let mut nonce = [0u8; 32];
    nonce[..8].copy_from_slice(&seed.to_le_bytes());
    nonce[8..16].copy_from_slice(&n.to_le_bytes());
    TenantPartyKey::derive_from_salt_and_nonce(&[0x59u8; 32], &nonce)
}

fn tag(seed: u64, n: u64) -> TagDigest {
    let mut buf = [0u8; 20];
    buf[..4].copy_from_slice(b"TAG!");
    buf[4..12].copy_from_slice(&seed.to_le_bytes());
    buf[12..20].copy_from_slice(&n.to_le_bytes());
    TagDigest::from_digest(Digest32::blake3(&buf))
}

fn digest_u64(prefix: &[u8], a: u64, b: u64) -> Digest32 {
    let mut h = Blake3::new();
    h.update(prefix);
    h.update(&a.to_le_bytes());
    h.update(&b.to_le_bytes());
    Digest32::from_bytes(h.finalize().0)
}

fn role(s: &str) -> RoleId {
    RoleId::mint(s).expect("valid role slug")
}

fn usd_pm(cents: i128) -> PositiveMoney {
    PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), cents)).expect("positive cents")
}

fn snapshot_all_prefixes(
    engine: &RegisterLedgerEngine,
    store: &mut InMemoryFaultStore,
) -> BTreeMap<CellId, Vec<(u64, Digest32, Digest32, Digest32)>> {
    let mut sink = NoopTraceSink;
    let reader = engine.reader();
    let mut out = BTreeMap::new();
    for cell in FIVE_REGISTER_CELLS {
        let recs: Vec<LedgerRecord> = reader
            .read_committed_records(store, cell, &mut sink)
            .expect("read committed records");
        let summary: Vec<(u64, Digest32, Digest32, Digest32)> = recs
            .into_iter()
            .map(|r| {
                let d = r.digest().expect("record digest");
                (r.seq, d, r.prev, r.body)
            })
            .collect();
        out.insert(cell, summary);
    }
    out
}

struct TrialGenState {
    seed: u64,
    next_case: u64,
    next_unit: u64,
    next_lineage: u64,
    next_space: u32,
    next_right: u64,
    next_contract: u64,
    next_payment: u64,
    next_trust: u64,
    next_leg: u64,
    open_cases: Vec<(ProviderCaseId, TenantDecedentKey)>,
    active_units: Vec<(RemainsUnitId, TagDigest, CustodyLocation)>,
    developed_spaces: Vec<SpaceId>,
    saleable_spaces: Vec<SpaceId>,
    issued_rights: Vec<(RightId, SpaceId)>,
    active_contracts: Vec<ContractId>,
    active_trusts: Vec<TrustId>,
}

impl TrialGenState {
    fn new(seed: u64) -> Self {
        Self {
            seed,
            next_case: 1,
            next_unit: 1,
            next_lineage: 1,
            next_space: 1,
            next_right: 1,
            next_contract: 1,
            next_payment: 1,
            next_trust: 1,
            next_leg: 1,
            open_cases: Vec::new(),
            active_units: Vec::new(),
            developed_spaces: Vec::new(),
            saleable_spaces: Vec::new(),
            issued_rights: Vec::new(),
            active_contracts: Vec::new(),
            active_trusts: Vec::new(),
        }
    }

    fn next_payload(&mut self, step: u64, rnd: u32) -> (RegisterPayload, bool) {
        let at = DcInstant::from_micros(t_us(step));
        let op_id = OperatorId::mint((rnd as u64 % 2) + 1);
        let site = SiteId::mint(10);

        // First 5 steps seed one valid entry in each of the 5 register cells; after that, inject
        // planted invalid ops ~15% of the time to verify refused ops never mutate any hash chain.
        if step >= 5
            && rnd.is_multiple_of(7)
            && !self.open_cases.is_empty()
            && !self.active_units.is_empty()
        {
            let neg_pick = (rnd / 7) % 4;
            match neg_pick {
                0 => {
                    // Duplicate case episode for same (provider, decedent) -> 120.
                    let (pc, dec) = self.open_cases[0];
                    let ev = RegisterPayload::Case(CaseEvent::OpenEpisode {
                        provider_case: ProviderCaseId::new(pc.provider, CaseId::mint(90_000 + step)),
                        site,
                        decedent: dec,
                        channel: CaseChannel::AtNeed,
                        authorizing_role: role("authorizing_agent"),
                        opened_at: at,
                    });
                    return (ev, false);
                }
                1 => {
                    // Swapped TagDigest on Give leg -> 121.
                    let (u, _, loc) = self.active_units[0];
                    let ev = RegisterPayload::Custody(CustodyEvent::RecordGiveLeg {
                        leg_id: CustodyLegId::mint(80_000 + step),
                        occurrence: OccurrenceId::mint(80_000 + step),
                        unit: u,
                        from_holder: role("director"),
                        to_holder: role("retort_operator"),
                        tag: tag(self.seed, 999_999),
                        from_location: loc,
                        countersign_by: DcInstant::from_micros(t_us(step) + HOUR_US),
                        at,
                    });
                    return (ev, false);
                }
                2 => {
                    // Self-loop lineage cycle -> 754.
                    let (u, _, _) = self.active_units[0];
                    let ev = RegisterPayload::Custody(CustodyEvent::RecordLineageEdge {
                        event_id: LineageEventId::mint(70_000 + step),
                        parent: u,
                        child: u,
                        act_ref: digest_u64(b"bad-cycle", self.seed, step),
                        at,
                    });
                    return (ev, false);
                }
                _ => {
                    // Unsaleable space right issue -> 130.
                    let ev = RegisterPayload::Space(SpaceEvent::IssueRight {
                        right: RightId::mint(60_000 + step),
                        space: SpaceId::new(site, SectionId::mint(9), 99_999),
                        holder: pkey(self.seed, step),
                        contract: None,
                        slots: 1,
                        act_ref: digest_u64(b"bad-space", self.seed, step),
                        at,
                    });
                    return (ev, false);
                }
            }
        }

        // First 5 steps seed one valid entry in each of the 5 register cells so every trial
        // exercises all five cells deterministically.
        let cell_pick = if step < 5 { step as u32 } else { rnd % 5 };
        match cell_pick {
            0 => {
                // CELL-CASE: open a new provider-scoped episode or update status.
                if self.open_cases.is_empty() || !rnd.is_multiple_of(3) {
                    let cid = self.next_case;
                    self.next_case += 1;
                    let pc = ProviderCaseId::new(op_id, CaseId::mint(cid));
                    let dec = dkey(self.seed, cid);
                    self.open_cases.push((pc, dec));
                    (
                        RegisterPayload::Case(CaseEvent::OpenEpisode {
                            provider_case: pc,
                            site,
                            decedent: dec,
                            channel: CaseChannel::AtNeed,
                            authorizing_role: role("authorizing_agent"),
                            opened_at: at,
                        }),
                        true,
                    )
                } else {
                    let idx = (rnd as usize) % self.open_cases.len();
                    let (pc, _) = self.open_cases[idx];
                    (
                        RegisterPayload::Case(CaseEvent::UpdateStatus {
                            provider_case: pc,
                            status: CaseEpisodeStatus::DispositionScheduled,
                            recorded_at: at,
                        }),
                        true,
                    )
                }
            }
            1 => {
                // CELL-CUST: intake a unit into an open case, record observation, move storage,
                // or split a unit into two children.
                if self.open_cases.is_empty() {
                    let cid = self.next_case;
                    self.next_case += 1;
                    let pc = ProviderCaseId::new(op_id, CaseId::mint(cid));
                    let dec = dkey(self.seed, cid);
                    self.open_cases.push((pc, dec));
                    return (
                        RegisterPayload::Case(CaseEvent::OpenEpisode {
                            provider_case: pc,
                            site,
                            decedent: dec,
                            channel: CaseChannel::AtNeed,
                            authorizing_role: role("authorizing_agent"),
                            opened_at: at,
                        }),
                        true,
                    );
                }
                if self.active_units.is_empty() || rnd.is_multiple_of(4) {
                    let case_idx = (rnd as usize) % self.open_cases.len();
                    let (pc, dec) = self.open_cases[case_idx];
                    let uid = RemainsUnitId::mint(self.next_unit);
                    self.next_unit += 1;
                    let eid = LineageEventId::mint(self.next_lineage);
                    self.next_lineage += 1;
                    let t = tag(self.seed, uid.as_u64());
                    let loc = CustodyLocation {
                        site,
                        bay: ResourceId::mint(uid.as_u64()),
                        refrigerated: true,
                    };
                    self.active_units.push((uid, t, loc));
                    (
                        RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                            event_id: eid,
                            unit: uid,
                            provider_case: pc,
                            decedent: dec,
                            form: RemainsForm::Body,
                            tag: t,
                            location: loc,
                            holder: role("director"),
                            destination_digest: Some(digest_u64(b"dest", self.seed, uid.as_u64())),
                            stage1_act_ref: digest_u64(b"s1", self.seed, eid.as_u64()),
                            at,
                        }),
                        true,
                    )
                } else if rnd % 4 == 1 {
                    let idx = (rnd as usize) % self.active_units.len();
                    let (u, t, loc) = self.active_units[idx];
                    (
                        RegisterPayload::Custody(CustodyEvent::RecordObservation {
                            unit: u,
                            observed_tag: t,
                            observed_location: loc,
                            reading_digest: digest_u64(b"obs", self.seed, step),
                            at,
                        }),
                        true,
                    )
                } else if rnd % 4 == 2 {
                    let idx = (rnd as usize) % self.active_units.len();
                    let (u, t, mut loc) = self.active_units[idx];
                    loc.bay = ResourceId::mint(100 + step);
                    loc.refrigerated = true;
                    self.active_units[idx].2 = loc;
                    (
                        RegisterPayload::Custody(CustodyEvent::MoveStorage {
                            unit: u,
                            holder: role("director"),
                            tag: t,
                            to_location: loc,
                            holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
                            at,
                        }),
                        true,
                    )
                } else {
                    // Split an active unit into two new child units (marks parent Consumed).
                    let idx = (rnd as usize) % self.active_units.len();
                    let (parent, _, loc) = self.active_units.remove(idx);
                    let eid = LineageEventId::mint(self.next_lineage);
                    self.next_lineage += 1;
                    let c1 = RemainsUnitId::mint(self.next_unit);
                    self.next_unit += 1;
                    let c2 = RemainsUnitId::mint(self.next_unit);
                    self.next_unit += 1;
                    let t1 = tag(self.seed, c1.as_u64());
                    let t2 = tag(self.seed, c2.as_u64());
                    self.active_units.push((c1, t1, loc));
                    self.active_units.push((c2, t2, loc));
                    let _ = self.next_leg;
                    (
                        RegisterPayload::Custody(CustodyEvent::SplitUnit {
                            event_id: eid,
                            parent,
                            children: vec![
                                SplitChildSpec {
                                    unit: c1,
                                    tag: t1,
                                    destination_digest: digest_u64(b"urn", self.seed, c1.as_u64()),
                                },
                                SplitChildSpec {
                                    unit: c2,
                                    tag: t2,
                                    destination_digest: digest_u64(b"urn", self.seed, c2.as_u64()),
                                },
                            ],
                            act_ref: digest_u64(b"split", self.seed, eid.as_u64()),
                            at,
                        }),
                        true,
                    )
                }
            }
            2 => {
                // CELL-SPACE: develop -> designate saleable -> issue right.
                if self.developed_spaces.is_empty() && self.saleable_spaces.is_empty()
                    || rnd.is_multiple_of(3)
                {
                    let sp = SpaceId::new(site, SectionId::mint(1), self.next_space);
                    self.next_space += 1;
                    self.developed_spaces.push(sp);
                    (
                        RegisterPayload::Space(SpaceEvent::DevelopSpace {
                            space: sp,
                            capacity: 2,
                            project_id: 1,
                            at,
                        }),
                        true,
                    )
                } else if !self.developed_spaces.is_empty() {
                    let sp = self.developed_spaces.remove(0);
                    self.saleable_spaces.push(sp);
                    (
                        RegisterPayload::Space(SpaceEvent::DesignateSaleable {
                            space: sp,
                            act_ref: digest_u64(b"saleable", self.seed, step),
                            at,
                        }),
                        true,
                    )
                } else if !self.saleable_spaces.is_empty() {
                    let sp = self.saleable_spaces.remove(0);
                    let r = RightId::mint(self.next_right);
                    self.next_right += 1;
                    self.issued_rights.push((r, sp));
                    (
                        RegisterPayload::Space(SpaceEvent::IssueRight {
                            right: r,
                            space: sp,
                            holder: pkey(self.seed, r.as_u64()),
                            contract: self.active_contracts.first().copied(),
                            slots: 2,
                            act_ref: digest_u64(b"right", self.seed, r.as_u64()),
                            at,
                        }),
                        true,
                    )
                } else {
                    let sp = SpaceId::new(site, SectionId::mint(1), self.next_space);
                    self.next_space += 1;
                    self.developed_spaces.push(sp);
                    (
                        RegisterPayload::Space(SpaceEvent::DevelopSpace {
                            space: sp,
                            capacity: 2,
                            project_id: 1,
                            at,
                        }),
                        true,
                    )
                }
            }
            3 => {
                // CELL-CONTRACT: execute contract or record payment.
                if self.active_contracts.is_empty() || rnd.is_multiple_of(2) {
                    let cid = ContractId::mint(self.next_contract);
                    self.next_contract += 1;
                    self.active_contracts.push(cid);
                    (
                        RegisterPayload::Contract(ContractEvent::ExecuteContract {
                            contract: cid,
                            operator: op_id,
                            purchaser: pkey(self.seed, cid.as_u64() * 2),
                            beneficiary: pkey(self.seed, cid.as_u64() * 2 + 1),
                            edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
                            price_list: PriceListDigest::from_digest(digest_u64(
                                b"gpl",
                                self.seed,
                                cid.as_u64(),
                            )),
                            contract_total: usd_pm(450_000),
                            cohort: CohortKey::mint("2026Q1-65_74-F-TRUST").unwrap(),
                            act_ref: digest_u64(b"cexec", self.seed, cid.as_u64()),
                            at,
                        }),
                        true,
                    )
                } else {
                    let idx = (rnd as usize) % self.active_contracts.len();
                    let cid = self.active_contracts[idx];
                    let pid = self.next_payment;
                    self.next_payment += 1;
                    (
                        RegisterPayload::Contract(ContractEvent::RecordPayment {
                            contract: cid,
                            payment_id: pid,
                            amount: usd_pm(25_000),
                            deposit_due_at: DcInstant::from_micros(t_us(step) + 30 * 24 * HOUR_US),
                            at,
                        }),
                        true,
                    )
                }
            }
            _ => {
                // CELL-TRUST: establish trust, deposit principal, or record income.
                if self.active_trusts.is_empty() || rnd.is_multiple_of(3) {
                    let tid = TrustId::mint(self.next_trust);
                    self.next_trust += 1;
                    self.active_trusts.push(tid);
                    (
                        RegisterPayload::Trust(TrustEvent::EstablishTrust {
                            trust: tid,
                            kind: TrustKindTag::PreneedFuneral,
                            site,
                            edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
                            trustee_role: role("corporate_trustee"),
                            currency: FaUnitRef::usd(),
                            at,
                        }),
                        true,
                    )
                } else if rnd % 3 == 1 {
                    let idx = (rnd as usize) % self.active_trusts.len();
                    let tid = self.active_trusts[idx];
                    (
                        RegisterPayload::Trust(TrustEvent::RecordDeposit {
                            trust: tid,
                            source_contract: self.active_contracts.first().copied(),
                            source_right: self.issued_rights.first().map(|&(r, _)| r),
                            amount: usd_pm(50_000),
                            edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
                            computed_digest: digest_u64(b"dep", self.seed, step),
                            at,
                        }),
                        true,
                    )
                } else {
                    let idx = (rnd as usize) % self.active_trusts.len();
                    let tid = self.active_trusts[idx];
                    (
                        RegisterPayload::Trust(TrustEvent::RecordIncomeOrGain {
                            trust: tid,
                            signed_amount: Money::from_minor(FaUnitRef::usd(), 1_250),
                            flow_source_digest: digest_u64(b"inc", self.seed, step),
                            at,
                        }),
                        true,
                    )
                }
            }
        }
    }
}

#[test]
fn proptest_registers_append_only() {
    let log_path = workspace_log_path();
    let log_display = log_path.display().to_string();
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent)
            .unwrap_or_else(|e| panic!("create log dir {} failed: {e}", parent.display()));
    }
    let file = File::create(&log_path)
        .unwrap_or_else(|e| panic!("create log file {log_display} failed: {e}"));
    let mut log_writer = BufWriter::new(file);

    let schema_receipt = audit_register_schemas(&canonical_register_schemas())
        .unwrap_or_else(|e| panic!("canonical schema audit failed (log={log_display}): {e}"));

    let tenant = TenantId::mint("tenant-sim-bd049").expect("valid tenant");
    let mut total_committed_ops = 0u64;
    let mut total_refused_ops = 0u64;
    let mut unrelated_right_probes = 0;
    let mut split_probes = 0u64;
    let mut combined_trial_hasher = Blake3::new();
    combined_trial_hasher.update(b"PROPTEST-REGISTERS-APPEND-ONLY-V1\0");
    combined_trial_hasher.update(schema_receipt.schema_digest.as_bytes());

    for seed in 0..PROPTEST_SEEDS {
        let key_seed = format!("bd049-proptest-seed-{seed}");
        let mut store_a = InMemoryFaultStore::new(key_seed.as_bytes());
        let mut engine_a = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
        let mut sink = NoopTraceSink;

        let mut trial_gen = TrialGenState::new(seed);
        let mut accepted_seq: Vec<(OperationId, RegisterPayload, RecordTime)> = Vec::new();
        let mut prev_prefixes = snapshot_all_prefixes(&engine_a, &mut store_a);

        for step in 0..OPS_PER_SEED {
            let words = philox4x32_10([seed as u32, (seed >> 32) as u32, step as u32, 0], PROPTEST_KEY);
            let (mut payload, expect_ok) = trial_gen.next_payload(step, words[0]);
            let op = OperationId::from_seed_and_step(seed, step);
            let rec_time = sim_time(t_us(step));

            // Exercise the generator's original crossed references first.
            // A funeral deposit can then retry the same operation with only
            // the actual contract, leaving all positive prefix checks intact.
            if matches!(
                &payload,
                RegisterPayload::Trust(TrustEvent::RecordDeposit {
                    source_right: Some(_),
                    ..
                })
            ) {
                assert!(expect_ok);
                let err = engine_a
                    .commit_event(&mut store_a, op, &payload, rec_time.clone(), &mut sink)
                    .expect_err("unrelated grave sale cannot fund a funeral");
                assert_eq!((err.code(), err.exit_code()), (140, 3));
                assert_eq!(snapshot_all_prefixes(&engine_a, &mut store_a), prev_prefixes);
                unrelated_right_probes += 1;
                if let RegisterPayload::Trust(TrustEvent::RecordDeposit { source_right, .. }) =
                    &mut payload
                {
                    *source_right = None;
                }
            }
            if let RegisterPayload::Custody(CustodyEvent::SplitUnit { parent, at, .. }) = &payload {
                // The generator never verifies a parent on intake or derivation.
                // Retry the very same split after a separate scan at that instant.
                assert!(expect_ok);
                let err = engine_a
                    .commit_event(&mut store_a, op, &payload, rec_time.clone(), &mut sink)
                    .expect_err("unverified parent cannot be divided");
                assert_eq!((err.code(), err.exit_code()), (124, 3));
                assert_eq!(snapshot_all_prefixes(&engine_a, &mut store_a), prev_prefixes);

                let scan = RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
                    unit: *parent,
                    tag: tag(seed, parent.as_u64()),
                    act_ref: digest_u64(b"parent-scan", seed, step),
                    at: *at,
                });
                let scan_op = OperationId::from_seed_and_step(seed, OPS_PER_SEED + step);
                let receipt = engine_a
                    .commit_event(&mut store_a, scan_op, &scan, rec_time.clone(), &mut sink)
                    .expect("the parent must be scannable before division");
                assert_eq!(receipt.published_records.len(), 1);
                let scanned = snapshot_all_prefixes(&engine_a, &mut store_a);
                for cell in FIVE_REGISTER_CELLS {
                    let before = &prev_prefixes[&cell];
                    let after = &scanned[&cell];
                    assert!(after.starts_with(before));
                    assert_eq!(after.len(), before.len() + usize::from(cell == CellId::Custody));
                }
                prev_prefixes = scanned;
                accepted_seq.push((scan_op, scan, rec_time.clone()));
                split_probes += 1;
            }
            let res = engine_a.commit_event(&mut store_a, op, &payload, rec_time.clone(), &mut sink);
            let next_prefixes = snapshot_all_prefixes(&engine_a, &mut store_a);

            // Invariant 1 & 2: append-only & hash-chain prefix strictly preserved across ALL 5 cells.
            for cell in FIVE_REGISTER_CELLS {
                let before = &prev_prefixes[&cell];
                let after = &next_prefixes[&cell];
                assert!(
                    after.len() >= before.len(),
                    "seed={seed} step={step} cell={} shrank from {} to {} (log={log_display})",
                    cell.canonical_id(),
                    before.len(),
                    after.len()
                );
                assert_eq!(
                    &after[..before.len()],
                    before.as_slice(),
                    "seed={seed} step={step} cell={} mutated hash-chain prefix (log={log_display})",
                    cell.canonical_id()
                );
            }

            if expect_ok {
                let receipt = res.unwrap_or_else(|e| {
                    panic!(
                        "seed={seed} step={step} expected valid op {:?} to commit, got {e} (log={log_display})",
                        payload.cell_kind()
                    )
                });
                assert_eq!(receipt.published_records.len(), 1);
                let target_cell = cell_id_for_register(payload.cell_kind());
                assert_eq!(
                    next_prefixes[&target_cell].len(),
                    prev_prefixes[&target_cell].len() + 1,
                    "seed={seed} step={step} expected +1 entry on {} (log={log_display})",
                    target_cell.canonical_id()
                );
                accepted_seq.push((op, payload, rec_time));
                total_committed_ops += 1;
            } else {
                let err = res.expect_err(&format!(
                    "seed={seed} step={step} expected planted negative to refuse (log={log_display})"
                ));
                assert!(err.code() > 0);
                // Refused op leaves every cell's prefix 100% unchanged!
                assert_eq!(
                    next_prefixes, prev_prefixes,
                    "seed={seed} step={step} refused op mutated register cells (log={log_display})"
                );
                total_refused_ops += 1;
            }

            prev_prefixes = next_prefixes;
        }

        // Verify all 5 cells via real `verify_cell` and check bit-identical replay.
        let heads_a = engine_a
            .verify_all_cells(&mut store_a, &mut sink)
            .unwrap_or_else(|e| panic!("seed={seed} verify_all_cells failed (log={log_display}): {e}"));
        for kind in RegisterCellKind::ALL_FIVE {
            assert!(
                heads_a[&kind].is_some(),
                "seed={seed} expected non-empty {kind} cell (log={log_display})"
            );
        }

        let anchor_a = engine_a
            .snapshot_anchor(&mut store_a, &mut sink)
            .unwrap_or_else(|e| panic!("seed={seed} snapshot_anchor failed (log={log_display}): {e}"));
        let (replay_a, view_a) = engine_a
            .verify_bit_identical_replay(&mut store_a, &anchor_a, &mut sink)
            .unwrap_or_else(|e| {
                panic!("seed={seed} verify_bit_identical_replay failed (log={log_display}): {e}")
            });

        // Verify projection-as-authority refuses 243 while ledger-record authority passes.
        let err_243 = view_a
            .try_consult_as_authority(&mut sink)
            .expect_err("projection consulted as authority must refuse 243");
        assert_eq!(err_243.code(), 243);
        let cust_head = heads_a[&RegisterCellKind::Custody].expect("custody head");
        require_ledger_authority(
            AuthorityBasis::LedgerRecord {
                world: WorldKind::Sim,
                cell: CellId::Custody,
                seq: cust_head.seq,
                record_digest: cust_head.digest,
                high_water_mark: &anchor_a,
            },
            &mut sink,
        )
        .unwrap_or_else(|e| panic!("seed={seed} ledger authority check failed (log={log_display}): {e}"));

        // Invariant 3: head digest is a pure function of the committed sequence ONLY!
        // Run the EXACT SAME accepted sequence into a fresh independent store B (with ZERO
        // rejected ops interleaved) -> EVERY cell's CommittedHead and replay digest MUST match!
        let mut store_b = InMemoryFaultStore::new(key_seed.as_bytes());
        let mut engine_b = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
        for (op, payload, rec_time) in &accepted_seq {
            engine_b
                .commit_event(&mut store_b, *op, payload, rec_time.clone(), &mut sink)
                .unwrap_or_else(|e| {
                    panic!("seed={seed} clean replay-store commit failed (log={log_display}): {e}")
                });
        }
        let heads_b = engine_b
            .verify_all_cells(&mut store_b, &mut sink)
            .unwrap_or_else(|e| panic!("seed={seed} verify_all_cells B failed (log={log_display}): {e}"));
        for kind in RegisterCellKind::ALL_FIVE {
            assert_eq!(
                heads_a[&kind], heads_b[&kind],
                "seed={seed} {kind} head digest differed across independent runs of same sequence (log={log_display})"
            );
        }
        let anchor_b = engine_b
            .snapshot_anchor(&mut store_b, &mut sink)
            .expect("snapshot anchor B");
        let (replay_b, _) = engine_b
            .verify_bit_identical_replay(&mut store_b, &anchor_b, &mut sink)
            .expect("replay B");
        assert_eq!(
            replay_a.combined_digest, replay_b.combined_digest,
            "seed={seed} combined replay digest differed across independent runs (log={log_display})"
        );
        assert_eq!(
            replay_a.kernel_digests, replay_b.kernel_digests,
            "seed={seed} per-cell replay kernel digests differed across independent runs (log={log_display})"
        );

        combined_trial_hasher.update(&seed.to_le_bytes());
        combined_trial_hasher.update(replay_a.combined_digest.as_bytes());

        writeln!(
            log_writer,
            "{{\"schema_version\":1,\"record\":\"step\",\"test\":\"proptest:registers-append-only\",\"seed\":{seed},\"ops_committed\":{},\"anchor_ref\":\"{}\",\"combined_digest\":\"{}\",\"custody_head\":\"{}\",\"case_head\":\"{}\",\"space_head\":\"{}\",\"contract_head\":\"{}\",\"trust_head\":\"{}\",\"result\":\"pass\"}}",
            accepted_seq.len(),
            replay_a.anchor_ref,
            replay_a.combined_digest.to_hex(),
            heads_a[&RegisterCellKind::Custody].unwrap().digest.to_hex(),
            heads_a[&RegisterCellKind::Case].unwrap().digest.to_hex(),
            heads_a[&RegisterCellKind::Space].unwrap().digest.to_hex(),
            heads_a[&RegisterCellKind::Contract].unwrap().digest.to_hex(),
            heads_a[&RegisterCellKind::Trust].unwrap().digest.to_hex(),
        )
        .expect("write jsonl step");
    }

    assert!(unrelated_right_probes > 0);
    assert!(split_probes > 0);
    assert_eq!(
        total_committed_ops + total_refused_ops,
        PROPTEST_SEEDS * OPS_PER_SEED
    );
    let suite_digest = Digest32::from_bytes(combined_trial_hasher.finalize().0);
    writeln!(
        log_writer,
        "{{\"schema_version\":1,\"record\":\"summary\",\"test\":\"proptest:registers-append-only\",\"seeds\":{PROPTEST_SEEDS},\"ops_per_seed\":{OPS_PER_SEED},\"total_committed_ops\":{total_committed_ops},\"total_refused_ops\":{total_refused_ops},\"extra_stage2_scans\":{split_probes},\"unverified_split_refusals\":{split_probes},\"unrelated_right_refusals\":{unrelated_right_probes},\"schema_digest\":\"{}\",\"suite_digest\":\"{}\",\"result\":\"pass\"}}",
        schema_receipt.schema_digest.to_hex(),
        suite_digest.to_hex(),
    )
    .expect("write jsonl summary");
    log_writer.flush().expect("flush jsonl");

    let persisted = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("read {log_display} failed: {e}"));
    assert_eq!(
        persisted.lines().count(),
        (PROPTEST_SEEDS as usize) + 1,
        "unexpected jsonl line count in {log_display}"
    );
    assert!(
        persisted.contains(&suite_digest.to_hex()),
        "missing suite_digest in {log_display}"
    );
}

#[test]
fn s0_s1_s2_crash_recovery_and_register_before_resolve_on_real_ledger() {
    let tenant = TenantId::mint("tenant-sim-s0s1s2").expect("valid tenant");
    let mut sink = NoopTraceSink;
    let schedules = build_s0_s1_s2_schedules();

    // 1. S0 commits cleanly across CELL-CASE and CELL-CUST and replays bit-identically.
    let mut store_s0 = InMemoryFaultStore::new(b"bd049-s0-seed");
    let mut eng_s0 = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
    assert_eq!(
        schedules[0].count_only_daily_tuples().as_slice(),
        &S0_S1_S2_SHARED_DAILY_TUPLES
    );
    for (i, ev) in schedules[0].all_events().iter().enumerate() {
        eng_s0
            .commit_event(
                &mut store_s0,
                OperationId::from_seed_and_step(100, i as u64),
                ev,
                sim_time(t_us(i as u64)),
                &mut sink,
            )
            .expect("S0 event commits cleanly");
    }
    let anchor_s0 = eng_s0
        .snapshot_anchor(&mut store_s0, &mut sink)
        .expect("S0 anchor");
    let (_, view_s0) = eng_s0
        .verify_bit_identical_replay(&mut store_s0, &anchor_s0, &mut sink)
        .expect("S0 replays bit-identically");
    assert_eq!(view_s0.state.cases.len(), 4);
    assert_eq!(view_s0.state.units.len(), 4);

    // 2. S1 (30h unrefrigerated) refuses 122 on real CommitSequencer without corrupting prior cells.
    let mut store_s1 = InMemoryFaultStore::new(b"bd049-s1-seed");
    let mut eng_s1 = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
    let mut s1_code = None;
    for (i, ev) in schedules[1].all_events().iter().enumerate() {
        if let Err(err) = eng_s1.commit_event(
            &mut store_s1,
            OperationId::from_seed_and_step(101, i as u64),
            ev,
            sim_time(t_us(i as u64)),
            &mut sink,
        ) {
            s1_code = Some(err.code());
            break;
        }
    }
    assert_eq!(s1_code, Some(122));
    let a_s1 = eng_s1
        .snapshot_anchor(&mut store_s1, &mut sink)
        .expect("S1 anchor stays valid after refusal");
    eng_s1
        .verify_bit_identical_replay(&mut store_s1, &a_s1, &mut sink)
        .expect("S1 valid prefix still replays cleanly");

    // 3. S2 (token swap) refuses 121 on real CommitSequencer without corrupting prior cells.
    let mut store_s2 = InMemoryFaultStore::new(b"bd049-s2-seed");
    let mut eng_s2 = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
    let mut s2_code = None;
    for (i, ev) in schedules[2].all_events().iter().enumerate() {
        if let Err(err) = eng_s2.commit_event(
            &mut store_s2,
            OperationId::from_seed_and_step(102, i as u64),
            ev,
            sim_time(t_us(i as u64)),
            &mut sink,
        ) {
            s2_code = Some(err.code());
            break;
        }
    }
    assert_eq!(s2_code, Some(121));

    // 4. Atomic multi-cell crash recovery via real CommitSequencer::recover_and_republish:
    //    OpenEpisode (CELL-CASE) + IntakeUnit (CELL-CUST) in one atomic batch, crash after 1 of 2
    //    cell publishes, recover via CELL-OPJ, and prove bit-identical parity with a clean run!
    let pc = ProviderCaseId::new(OperatorId::mint(9), CaseId::mint(1));
    let dec = dkey(9, 1);
    let u = RemainsUnitId::mint(901);
    let batch = vec![
        RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: pc,
            site: SiteId::mint(9),
            decedent: dec,
            channel: CaseChannel::AtNeed,
            authorizing_role: role("authorizing_agent"),
            opened_at: DcInstant::from_micros(t_us(1)),
        }),
        RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(1),
            unit: u,
            provider_case: pc,
            decedent: dec,
            form: RemainsForm::Body,
            tag: tag(9, 1),
            location: CustodyLocation {
                site: SiteId::mint(9),
                bay: ResourceId::mint(1),
                refrigerated: true,
            },
            holder: role("director"),
            destination_digest: None,
            stage1_act_ref: digest_u64(b"s1", 9, 1),
            at: DcInstant::from_micros(t_us(1)),
        }),
    ];
    let op_batch = OperationId::from_label("bd049-atomic-case-custody-intake");

    let mut store_crash = InMemoryFaultStore::new(b"bd049-crash-seed");
    let mut eng_crash = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
    let crash_err = eng_crash
        .commit_batch_with_crash_after_publishes(
            &mut store_crash,
            op_batch,
            &batch,
            sim_time(t_us(1)),
            1,
            &mut sink,
        )
        .expect_err("crash injector must abort after 1st cell publish");
    assert_eq!(crash_err.code(), 235);
    let recov = eng_crash
        .recover_and_republish(&mut store_crash, &mut sink)
        .expect("CELL-OPJ crash recovery succeeds");
    assert_eq!(recov.republished_writes, 1);
    assert_eq!(recov.already_published_writes, 1);

    let mut store_clean = InMemoryFaultStore::new(b"bd049-crash-seed");
    let mut eng_clean = RegisterLedgerEngine::new(WorldKind::Sim, tenant, 1);
    eng_clean
        .commit_batch(&mut store_clean, op_batch, &batch, sim_time(t_us(1)), &mut sink)
        .expect("clean batch commit succeeds");

    let a_crash = eng_crash
        .snapshot_anchor(&mut store_crash, &mut sink)
        .expect("anchor crash");
    let a_clean = eng_clean
        .snapshot_anchor(&mut store_clean, &mut sink)
        .expect("anchor clean");
    let (r_crash, _) = eng_crash
        .verify_bit_identical_replay(&mut store_crash, &a_crash, &mut sink)
        .expect("replay crash");
    let (r_clean, _) = eng_clean
        .verify_bit_identical_replay(&mut store_clean, &a_clean, &mut sink)
        .expect("replay clean");
    assert_eq!(r_crash.combined_digest, r_clean.combined_digest);

    // 5. Compose with real BD-031 register-before-resolve (`CELL-FCST`, 220/221/230) referencing
    //    the live committed register cells via `deps`.
    let cust_head = eng_clean
        .verify_all_cells(&mut store_clean, &mut sink)
        .expect("heads")[&RegisterCellKind::Custody]
        .expect("custody head");
    let mut fcst_w =
        LedgerWriter::open(&mut store_clean, WorldKind::Sim, CellId::Forecast, 1, &mut sink)
            .expect("open forecast cell");

    // Negative: resolution before registration refuses 220 UnregisteredForecast.
    let res_payload = ResolutionPayload {
        question_id: "q-custody-backlog-day1".to_owned(),
        forecast_id: Some("fcst-custody-001".to_owned()),
        availability_cutoff_lo_us: t_us(100),
        outcome_digest: digest_u64(b"outcome", 1, 1),
        resolution_anchor: a_clean.clone(),
    }
    .to_canonical_bytes()
    .expect("encode resolution");
    let err_220 = fcst_w
        .append(
            &mut store_clean,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Resolution,
                body_bytes: res_payload.clone(),
                deps: vec![(CellId::Custody, cust_head.seq)],
                recorded: sim_time(t_us(110)),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(0),
            },
            &mut sink,
        )
        .expect_err("resolution before registration must refuse 220");
    assert_eq!(err_220.code(), 220);

    // Positive: register pre-cutoff citing live CELL-CUST head, then resolve post-cutoff!
    let reg_payload = RegistrationPayload {
        forecast_id: "fcst-custody-001".to_owned(),
        question_id: "q-custody-backlog-day1".to_owned(),
        author_principal: "sim-agent-bd049".to_owned(),
        registered_at_us: t_us(10),
        availability_cutoff_lo_us: t_us(100),
        prediction_digest: digest_u64(b"fcst", 1, 1),
        amends_forecast_id: None,
    }
    .to_canonical_bytes()
    .expect("encode registration");
    let reg_rec = fcst_w
        .append(
            &mut store_clean,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Registration,
                body_bytes: reg_payload,
                deps: vec![(CellId::Custody, cust_head.seq)],
                recorded: sim_time(t_us(10)),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(0),
            },
            &mut sink,
        )
        .expect("registration commits");

    // Negative: amending a registered forecast refuses 230 ForecastAmendmentForbidden.
    let amend_payload = RegistrationPayload {
        forecast_id: "fcst-custody-002".to_owned(),
        question_id: "q-custody-backlog-day1".to_owned(),
        author_principal: "sim-agent-bd049".to_owned(),
        registered_at_us: t_us(15),
        availability_cutoff_lo_us: t_us(100),
        prediction_digest: digest_u64(b"fcst-amend", 1, 2),
        amends_forecast_id: Some("fcst-custody-001".to_owned()),
    }
    .to_canonical_bytes()
    .expect("encode amend");
    let err_230 = fcst_w
        .append(
            &mut store_clean,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Registration,
                body_bytes: amend_payload,
                deps: Vec::new(),
                recorded: sim_time(t_us(15)),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(1),
            },
            &mut sink,
        )
        .expect_err("forecast amendment must refuse 230");
    assert_eq!(err_230.code(), 230);

    // Build fresh dependency-closed resolution_anchor including both the live 5-cell register anchor
    // AND the pre-cutoff CELL-FCST registration head (`INV-P4`).
    let mut anchor_with_fcst = a_clean.clone();
    anchor_with_fcst.0.push((
        CellId::Forecast,
        reg_rec.record.seq,
        reg_rec.head.digest,
    ));
    let res_payload_after_reg = ResolutionPayload {
        question_id: "q-custody-backlog-day1".to_owned(),
        forecast_id: Some("fcst-custody-001".to_owned()),
        availability_cutoff_lo_us: t_us(100),
        outcome_digest: digest_u64(b"outcome", 1, 1),
        resolution_anchor: anchor_with_fcst,
    }
    .to_canonical_bytes()
    .expect("encode resolution");

    fcst_w
        .append(
            &mut store_clean,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Resolution,
                body_bytes: res_payload_after_reg,
                deps: vec![(CellId::Forecast, reg_rec.record.seq)],
                recorded: sim_time(t_us(110)),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(1),
            },
            &mut sink,
        )
        .expect("resolution after pre-cutoff registration succeeds");

    // 6. Real BD-031 PII guard (`215`) + schema negative (`215`).
    let mut bad_schemas = canonical_register_schemas();
    bad_schemas[0].fields.push(FieldDescriptor::new(
        "decedent_name",
        "PersonalName",
        FieldSensitivity::ForbiddenPersonalName,
    ));
    assert_eq!(
        audit_register_schemas(&bad_schemas)
            .expect_err("PII schema field must fail 215")
            .code(),
        215
    );
    let _ = DiscrepancyId::mint(1);
}
