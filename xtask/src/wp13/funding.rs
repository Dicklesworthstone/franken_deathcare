//! Compare an unchallenged sale to a refused and retried one in separate
//! filesystem stores. Every assertion is against the persisted operation.

use super::*;

type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;

pub(super) fn verify(world_dir: &Path, repo_root: &Path, seed: u64) -> ResultOf<JsonValue> {
    let tenant = TenantId::mint(WP13_TENANT_SLUG)?;
    let keys = derive_key_seed(seed);
    let site = SiteId::mint(WP13_SITE_ID);
    let edition = EditionId::mint("ED-US-TX-2026-V1")?;
    let at = DcInstant::from_micros;
    let trust = TrustId::mint(178);
    let contract = ContractId::mint(178);
    let right = RightId::mint(178);
    let purchaser = sim_party_key(seed, 1);
    let op = |n| OperationId::from_seed_and_step(seed, n);
    let terms = TrustEvent::EstablishTrust {
        trust,
        kind: TrustKindTag::PerpetualCare,
        site,
        edition: edition.clone(),
        trustee_role: sim_role("corporate_trustee"),
        currency: FaUnitRef::usd(),
        at: at(0),
    };
    let mut setup = vec![
        RegisterPayload::Trust(terms.clone()),
        RegisterPayload::Trust(terms.opening_care_principal(usd_positive(41_200_000), at(1))?),
    ];
    for n in [178, 179] {
        let space = SpaceId::new(site, SectionId::mint(n), 1);
        setup.extend([
            RegisterPayload::Space(SpaceEvent::DevelopSpace {
                space,
                capacity: 1,
                project_id: 1,
                at: at(0),
            }),
            RegisterPayload::Space(SpaceEvent::DesignateSaleable {
                space,
                act_ref: sim_digest(b"saleable", seed, n),
                at: at(1),
            }),
        ]);
        if n == 179 {
            setup.push(RegisterPayload::Space(SpaceEvent::IssueRight {
                right: RightId::mint(n),
                space,
                holder: purchaser,
                contract: None,
                slots: 1,
                act_ref: sim_digest(b"right", seed, n),
                at: at(2),
            }));
        }
    }
    let execute = RegisterPayload::Contract(ContractEvent::ExecuteContract {
        contract,
        operator: OperatorId::mint(WP13_OPERATOR_ID),
        purchaser,
        beneficiary: sim_party_key(seed, 2),
        edition: edition.clone(),
        price_list: PriceListDigest::from_digest(sim_digest(b"price-list", seed, 178)),
        contract_total: usd_positive(100_000),
        cohort: CohortKey::mint("2026Q1-65_74-F-TRUST")?,
        act_ref: sim_digest(b"contract", seed, 178),
        at: at(10),
    });
    let sale = |tick| {
        RegisterPayload::Space(SpaceEvent::IssueRight {
            right,
            space: SpaceId::new(site, SectionId::mint(178), 1),
            holder: purchaser,
            contract: Some(contract),
            slots: 1,
            act_ref: sim_digest(b"right", seed, 178),
            at: at(tick),
        })
    };
    let credit = |amount, at, source_contract| {
        RegisterPayload::Trust(TrustEvent::RecordDeposit {
            trust,
            source_contract,
            source_right: Some(right),
            amount: usd_positive(amount),
            edition: edition.clone(),
            computed_digest: sim_digest(b"principal", seed, 178),
            at,
        })
    };
    let batch = |tick, amount| {
        [
            sale(tick),
            execute.clone(),
            credit(amount, at(20), Some(contract)),
        ]
    };
    let accepted = batch(19, 1250);
    let future = batch(21, 1250);
    let later = credit(750, at(30), None);
    let mut typed = WorldRegisterProjection::new();
    let mut decoded = WorldRegisterProjection::new();
    let mut alternate = WorldRegisterProjection::new();
    let mut changed = terms.clone();
    if let TrustEvent::EstablishTrust { trustee_role, .. } = &mut changed {
        *trustee_role = sim_role("alternate_trustee");
    }
    let swapped_terms = RegisterPayload::Trust(changed.clone());
    let swapped_opening =
        RegisterPayload::Trust(changed.opening_care_principal(usd_positive(41_200_000), at(1))?);
    for p in setup.iter().chain(&accepted).chain([&later]) {
        let direct = typed.apply_payload(p, &mut NoopRegisterTraceSink)?;
        let folded = decoded.apply_canonical_bytes(
            p.cell_kind(),
            &p.to_canonical_bytes(),
            &mut NoopRegisterTraceSink,
        )?;
        if direct != folded || typed != decoded {
            return Err("funding payloads diverged before ledger replay".into());
        }
        let candidate = match p {
            RegisterPayload::Trust(TrustEvent::EstablishTrust { .. }) => &swapped_terms,
            RegisterPayload::Trust(TrustEvent::RecordDeposit {
                source_contract: None,
                source_right: None,
                ..
            }) => &swapped_opening,
            _ => p,
        };
        alternate.apply_payload(candidate, &mut NoopRegisterTraceSink)?;
    }
    let mut control = None;
    let mut observed = None;
    let mut sink = NoopTraceSink;
    for (path, challenge) in [
        ("wp13/funding-control", false),
        ("wp13/funding-retry", true),
    ] {
        let root = resolve_sandbox_rel(world_dir, path)?;
        let mut store = Wp13FsStore::open(root.clone(), &keys)?;
        let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
        engine.commit_batch(&mut store, op(1), &setup, sim_record_time(5), &mut sink)?;
        let initial = engine.snapshot_anchor(&mut store, &mut sink)?;
        let (_, baseline) = engine.verify_bit_identical_replay(&mut store, &initial, &mut sink)?;
        let files = || cohort_store_files(&root, "Zzsynthetic Qqexcluded");
        let before = files()?;
        if baseline.state.trusts.get(&trust).map(|t| t.principal_minor) != Some(41_200_000)
            || !baseline
                .state
                .rights
                .get(&RightId::mint(179))
                .is_some_and(|r| r.effective_at(at(20)))
            || baseline.state.rights.contains_key(&right)
            || before.is_empty()
        {
            return Err("opening principal or independent sale absent".into());
        }
        if challenge {
            let err = engine
                .commit_batch(&mut store, op(2), &future, sim_record_time(25), &mut sink)
                .err()
                .ok_or("credit accepted before the cited sale")?;
            let (exit, _, _) = register_ledger_error_json(&err, &[]);
            if (err.code(), err.exit_code(), exit) != (140, 3, 3)
                || engine.snapshot_anchor(&mut store, &mut sink)? != initial
                || engine
                    .replay_at_anchor(&mut store, &initial, &mut sink)?
                    .1
                    .state
                    != baseline.state
                || files()? != before
            {
                return Err("future sale changed persisted funding evidence".into());
            }
            let RegisterLedgerError::Domain(reason) = &err else {
                return Err("expected a trust-domain refusal".into());
            };
            let fix = reason.to_refusal().fix_hint().to_owned();
            if fix.is_empty() {
                return Err("missing recovery for ineffective source".into());
            }
            observed = Some((err.code(), exit, fix));
        }
        let receipt =
            engine.commit_batch(&mut store, op(2), &accepted, sim_record_time(25), &mut sink)?;
        engine.commit_event(&mut store, op(3), &later, sim_record_time(35), &mut sink)?;
        let end = engine.snapshot_anchor(&mut store, &mut sink)?;
        let committed = files()?;
        drop(store);
        let mut cold = Wp13FsStore::open(root.clone(), &keys)?;
        let mut reader = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
        let retry =
            reader.commit_batch(&mut cold, op(2), &accepted, sim_record_time(25), &mut sink)?;
        let conflict = reader
            .commit_batch(
                &mut cold,
                op(2),
                &batch(19, 1251),
                sim_record_time(25),
                &mut sink,
            )
            .err()
            .ok_or("different principal reused a committed id")?;
        let (_, replayed) = reader.verify_bit_identical_replay(&mut cold, &end, &mut sink)?;
        if replayed.state.compare_state(&typed).is_err()
            || replayed.state.state_digest() != alternate.state_digest()
            || replayed.state.compare_state(&alternate) != Err(RegisterCellKind::Trust)
        {
            return Err(
                "funding comparison missed alternate trustee or changed another cell".into(),
            );
        }
        if retry != receipt
            || (conflict.code(), conflict.exit_code()) != (231, 6)
            || reader.snapshot_anchor(&mut cold, &mut sink)? != end
            || files()? != committed
            || replayed.state != decoded
            || replayed.state.trusts.get(&trust).map(|t| t.principal_minor) != Some(41_202_000)
            || reader
                .replay_at_anchor(&mut cold, &initial, &mut sink)?
                .1
                .state
                != baseline.state
        {
            return Err("reopened funding cut, retry or conflict differs".into());
        }
        let outcome = (end, replayed.state, committed, retry, conflict.code());
        if challenge {
            if control.as_ref() != Some(&outcome) {
                return Err("funding retry differs from independent clean ledger".into());
            }
        } else {
            control = Some(outcome);
        }
    }
    let (end, state, _, receipt, conflict) = control.ok_or("missing clean funding ledger")?;
    let rejected_cell = state
        .compare_state(&alternate)
        .err()
        .ok_or("alternate trustee accepted")?;
    let (refusal, exit, fix) = observed.ok_or("missing linked-credit refusal")?;
    let source = Digest32::blake3(&fs::read(
        repo_root.join("crates/fdcare-world/src/registers/funding.rs"),
    )?);
    let account = state.trusts.get(&trust).ok_or("missing care account")?;
    let source_contract = state
        .contracts
        .get(&contract)
        .ok_or("missing funding contract")?;
    let entitlement = state.rights.get(&right).ok_or("missing funding right")?;
    let last = account
        .latest_contract_deposit
        .get(&contract)
        .ok_or("missing last credit")?;
    let [issued, _, deposit] = &accepted;
    let [rejected_sale, _, _] = &future;
    Ok(JsonValue::Object(
        [
            ("revision".into(), JsonValue::str(source.to_hex())),
            (
                "alternate_input".into(),
                JsonValue::str(swapped_terms.digest().to_hex()),
            ),
            (
                "rejected_cell".into(),
                JsonValue::str(rejected_cell.canonical_id()),
            ),
            (
                "contract".into(),
                JsonValue::Int(source_contract.contract.as_u64().into()),
            ),
            (
                "right".into(),
                JsonValue::Int(entitlement.right.as_u64().into()),
            ),
            (
                "issue".into(),
                JsonValue::Int(entitlement.issued_at.as_micros().into()),
            ),
            ("sale".into(), JsonValue::str(issued.digest().to_hex())),
            (
                "rejected_sale".into(),
                JsonValue::str(rejected_sale.digest().to_hex()),
            ),
            ("deposit".into(), JsonValue::str(deposit.digest().to_hex())),
            ("refusal".into(), JsonValue::Int(refusal.into())),
            ("fix".into(), JsonValue::str(fix)),
            ("exit".into(), JsonValue::Int(exit.into())),
            ("conflict".into(), JsonValue::Int(conflict.into())),
            (
                "retried_seq".into(),
                JsonValue::Int(receipt.journal_entry.seq.into()),
            ),
            (
                "last_credit".into(),
                JsonValue::Int(last.as_micros().into()),
            ),
            ("principal".into(), JsonValue::Int(account.principal_minor)),
            (
                "anchor".into(),
                JsonValue::str(end.to_anchor_ref()?.to_string()),
            ),
        ]
        .into_iter()
        .collect(),
    ))
}
