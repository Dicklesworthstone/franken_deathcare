//! Process-level custody orientation and authenticated evidence regressions.
use super::*;
use fdcare_cli::envelope::{DeadlineState, MAX_ENVELOPE_BYTES, parse_dc_instant_rfc3339};
use fdcare_core::ids::{
    CaseId, CustodyLegId, DiscrepancyId, MeasurandId, ModelFamilyId,
    ObjectionId, OccurrenceId, OperatorId, RemainsUnitId, ResourceId, RoleId, SiteId,
    TagDigest, TenantDecedentKey,
};
use fdcare_core::time::DcInstant;
use fdcare_ledger::forecast::{
    CutoffRule, ErrorAllocation, ErrorAllocationMethod, FiltrationSpec, ForecastDistribution,
    ForecastPurpose, ForecastRecord, ForecastRegistry, GuaranteeScope, LambdaRange, LossTransform,
    NullContract, NullDirection, Principal, PrincipalKind, RegistrationRule, ScoringRule,
    SegmentKey, SlotId, TestRegime, UpdateBlock,
};
use fdcare_ledger::ledger::LedgerWriter;
use fdcare_ledger::tape::{QuestionId, Section10Lane};
use fdcare_world::registers::{
    CaseChannel, CustodyLocation, CustodyState, DiscrepancyKind, LineageEventId,
    ProviderCaseId, RemainsForm,
};

pub(super) fn time(hour: i64) -> DcInstant {
    DcInstant::from_micros(1_700_000_000_000_000 + hour * 3_600_000_000)
}

fn replay(events: &[RegisterPayload]) -> WorldRegisterProjection {
    let mut projection = WorldRegisterProjection::new();
    for event in events {
        projection
            .apply_payload(event, &mut NoopRegisterTraceSink)
            .expect("all fixture events must replay before the handoff");
    }
    projection
}

fn settled(custody: &CustodyState) -> Option<(&RoleId, CustodyLocation)> {
    match custody {
        CustodyState::InCustody {
            holder, location, ..
        } => Some((holder, *location)),
        _ => None,
    }
}

pub(super) fn events() -> Vec<RegisterPayload> {
    let mut events = s0_prefix();
    // U-103 stays ambient; its estimated default deadline is hour 42.
    assert!(matches!(
        events.pop(),
        Some(RegisterPayload::Custody(CustodyEvent::MoveStorage { .. }))
    ));
    let projection = replay(&events);
    for (id, start, deadline) in [(101, 27, 28), (104, 31, 39)] {
        let unit = &projection.units[&RemainsUnitId::mint(id)];
        let (holder, location) = settled(&unit.custody).expect("fixture begins in custody");
        events.push(RegisterPayload::Custody(CustodyEvent::RecordGiveLeg {
            leg_id: CustodyLegId::mint(id),
            occurrence: OccurrenceId::mint(id),
            unit: unit.unit,
            from_holder: holder.clone(),
            to_holder: RoleId::mint("receiving_director").unwrap(),
            tag: unit.tag,
            from_location: location,
            countersign_by: time(deadline),
            at: time(start),
        }));
        if id == 101 {
            events.push(RegisterPayload::Custody(
                CustodyEvent::MarkTransferExpired {
                    unit: unit.unit,
                    discrepancy_id: DiscrepancyId::mint(401),
                    at: time(29),
                },
            ));
        }
    }
    events.push(RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy {
        discrepancy_id: DiscrepancyId::mint(402),
        kind: DiscrepancyKind::IdentityMismatch,
        unit: RemainsUnitId::mint(102),
        at: time(32),
    }));
    events.push(RegisterPayload::Custody(CustodyEvent::OpenObjection {
        objection_id: ObjectionId::mint(501),
        provider_case: projection.units[&RemainsUnitId::mint(104)].provider_case,
        at: time(33),
    }));
    events
}

fn source<'a>(envelope: &'a Envelope, name: &str) -> &'a JsonObject {
    arr(envelope.data(), "next_actions")
        .iter()
        .flat_map(|tier| arr(item(tier), "sources"))
        .map(item)
        .find(|source| text(source, "id") == name)
        .expect("source exists")
}

fn priority<'a>(envelope: &'a Envelope, id: &str) -> &'a JsonObject {
    arr(envelope.data(), "next_actions")
        .iter()
        .flat_map(|tier| arr(item(tier), "items"))
        .map(item)
        .find(|row| text(row, "id") == id)
        .expect("priority exists")
}

#[test]
fn an_observed_swap_reaches_the_custody_board_and_links_back_to_the_unit() {
    let epoch = (time(40).as_micros() / 1_000_000).to_string();
    let mut history = s0_prefix();
    let initial = replay(&history);
    let u = &initial.units[&RemainsUnitId::mint(103)];
    let (_, location) = settled(&u.custody).unwrap();
    let scan = |hour| {
        RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
            unit: u.unit,
            tag: u.tag,
            act_ref: Digest32::blake3(&[b'V', hour]),
            at: time(i64::from(hour)),
        })
    };
    let reading = Digest32::blake3(b"synthetic-conflicting-reading");
    let wrong = initial.units[&RemainsUnitId::mint(102)].tag;
    assert_ne!(wrong, u.tag);
    history.push(scan(37));
    history.push(RegisterPayload::Custody(CustodyEvent::RecordObservation {
        unit: u.unit,
        observed_tag: wrong,
        observed_location: location,
        reading_digest: reading,
        at: time(38),
    }));
    for pending in [true, false] {
        if !pending {
            history.push(scan(39));
        }
        let world = provision_events(&history);
        let before = partition_bytes(&world.dir.join("ledger"));
        let (_, board) = call_at(&world, &epoch, &["case", "board", "--focus", "custody"], 0);
        let (bytes, case) = call_at(&world, &epoch, &["case", "show", "C-1-3"], 0);
        let (_, snapshot) = call_at(&world, &epoch, &["ops", "snapshot"], 0);
        let (_, triage) = call_at(&world, &epoch, &["triage", "--focus", "custody"], 4);
        let (_, next) = call_at(&world, &epoch, &["next", "--count", "1"], 4);
        let count = usize::from(pending);
        let shown = arr(obj(board.data(), "board"), "cases");
        assert_eq!(shown.len(), count);
        assert_eq!(board.holds(), case.holds());
        assert_eq!(case.holds().len(), count);
        assert_eq!(
            snapshot
                .holds()
                .iter()
                .filter(|h| h.id == "TAG-U-103")
                .count(),
            count
        );
        assert_eq!(
            text(source(&triage, "identity_discrepancies"), "items_count"),
            count.to_string()
        );
        assert_eq!(
            text(obj(next.data(), "next"), "reserved_acts_proposed"),
            "0"
        );
        let links = case_links(&triage);
        assert_eq!(links.len(), count);
        assert_eq!(case_links(&next), links);
        let json = std::str::from_utf8(&bytes).unwrap();
        assert!(!json.contains(&reading.to_hex()));
        assert!(!json.contains(&wrong.as_digest().to_hex()));
        if pending {
            assert_eq!(text(item(&shown[0]), "case"), "C-1-3");
            let hold = &case.holds()[0];
            assert_eq!(hold.id, "TAG-U-103");
            assert_eq!(hold.predicate, "identity_token_mismatch");
            assert_eq!(hold.clears_on, "IdentityVerified(stage 2)");
            let alert = priority(&triage, &hold.id);
            assert!(text(alert, "why").contains("FDCARE-REF-121"));
            assert_eq!(links[0].argv[0], "C-1-3");
            assert_eq!(
                run_action(&world, &epoch, links[0], 0).holds(),
                case.holds()
            );
        }
        assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
    }
}

pub(super) fn assert_recovery_priorities(world: &World, epoch: &str, late: bool) {
    let count = usize::from(late);
    let (_, custody) = call_at(world, epoch, &["case", "board", "--focus", "custody"], 0);
    let (_, running) = call_at(world, epoch, &["case", "board", "--focus", "clocks"], 0);
    assert!(arr(obj(running.data(), "board"), "cases").is_empty());
    assert!(custody.deadlines().is_empty());
    let rows = arr(obj(custody.data(), "board"), "cases");
    assert_eq!(rows.len(), count);
    assert_eq!(custody.holds().len(), count);

    let (_, triage) = call_at(world, epoch, &["triage", "--focus", "custody"], 4);
    let breaches = source(&triage, "clock_breaches");
    assert_eq!(text(breaches, "state"), "live");
    assert_eq!(text(breaches, "items_count"), count.to_string());
    assert_eq!(text(source(&triage, "clocks_due_24h"), "items_count"), "0");
    let (_, next) = call_at(world, epoch, &["next", "--count", "1"], 4);
    assert_eq!(
        text(obj(next.data(), "next"), "reserved_acts_proposed"),
        "0"
    );
    let alerts = case_links(&triage);
    assert_eq!(alerts.len(), count);
    assert_eq!(case_links(&next), alerts);
    let snapshot = obj(obj(triage.data(), "context"), "custody_snapshot");
    if !late {
        assert!(snapshot.get("custody_digest_v3").is_none());
        return;
    }
    let row = item(&rows[0]);
    assert_eq!(text(row, "case"), "C-1-3");
    assert_eq!(text(row, "running_clocks"), "0");
    assert_eq!(row.get("next_clock"), Some(&JsonValue::Null));
    assert_eq!(
        text(item(&arr(row, "interlocks")[0]), "id"),
        "HOLDING-U-103"
    );
    assert_eq!(
        text(snapshot, "custody_digest_v3"),
        world
            .expected
            .cell_state_digest_v3(RegisterCellKind::Custody)
            .to_hex()
    );
    let alert = priority(&triage, "holding-breach-U-103");
    assert_eq!(text(alert, "source"), "clock_breaches");
    assert_eq!(alert.get("time_left_s"), Some(&JsonValue::Null));
    assert!(text(alert, "why").contains("FDCARE-REF-122"));
    assert_eq!(alerts[0].argv[0], "C-1-3");
    let linked = run_action(world, epoch, alerts[0], 0);
    assert_eq!(linked.holds(), custody.holds());
    assert!(linked.deadlines().is_empty());
}

fn assert_pending_transfer(
    world: &World,
    epoch: &str,
    case: &str,
    unit_id: &str,
    given: DcInstant,
    due: DcInstant,
    state: DeadlineState,
) -> Envelope {
    let args = ["case", "show", case];
    let (bytes, envelope) = call_at(world, epoch, &args, 0);
    assert_eq!(bytes, call_at(world, epoch, &args, 0).0);
    let unit = item(&arr(obj(envelope.data(), "custody"), "units")[0]);
    assert_eq!(text(unit, "unit"), unit_id);
    assert_eq!(text(unit, "state"), "InTransfer");
    assert_eq!(text(unit, "holder"), "licensed_director");
    let pending = obj(unit, "pending_transfer");
    let start = text(pending, "given_at");
    let end = text(pending, "countersign_by");
    assert_eq!(parse_dc_instant_rfc3339(start, "given").unwrap(), given);
    assert_eq!(parse_dc_instant_rfc3339(end, "due").unwrap(), due);
    assert_eq!(text(pending, "due_state"), state.as_str());
    let deadline = envelope
        .deadlines()
        .iter()
        .find(|d| d.kind == "CustodyCountersignature")
        .expect("sealed countersignature");
    assert_eq!(deadline.subject, unit_id);
    assert_eq!((deadline.due, deadline.state), (due, state));
    let (_, snapshot) = call_at(world, epoch, &["ops", "snapshot"], 0);
    assert!(snapshot.deadlines().contains(deadline));
    let first = &snapshot.next_actions()[0].command;
    assert_eq!(first.verb, "case show");
    // U-104 is due at hour 39, before U-103. Keep the exact case and page.
    assert_eq!(
        first.argv[..7],
        [
            "C-1-4", "--world", WORLD, "--json", "--limit", "16", "--cursor"
        ]
    );
    assert_eq!(first.argv.len(), 8);
    assert!(first.argv[7].ends_with(":0"));
    let summary = read_command(world, epoch)
        .args(["ops", "snapshot"])
        .output()
        .unwrap();
    assert!(summary.status.success());
    assert!(
        std::str::from_utf8(&summary.stdout)
            .unwrap()
            .contains(&format!(
                "{case}  {unit_id}  countersign by {end} ({})",
                state.as_str()
            ))
    );
    let plain = read_command(world, epoch).args(args).output().unwrap();
    assert!(plain.status.success());
    let output = std::str::from_utf8(&plain.stdout).unwrap();
    assert!(output.contains("holder licensed_director"));
    assert!(output.contains(&format!(
        "given at {start}  countersign by {end} ({})",
        state.as_str()
    )));
    assert_eq!(
        output.contains("ambient since"),
        text(unit, "environment") == "Ambient"
    );
    envelope
}

#[test]
fn triage_binds_the_reopened_unit_origin_and_recipient_without_exposing_them() {
    let epoch = (time(40).as_micros() / 1_000_000).to_string();
    let private = Digest32::blake3(b"synthetic-recipient-101");
    let mut seen = std::collections::BTreeSet::new();
    for (offset, recipient) in [(0, None), (0, Some(private)), (1, Some(private))] {
        let mut payloads = events();
        for payload in &mut payloads {
            if let RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                unit,
                at,
                destination_digest,
                ..
            }) = payload
                && *unit == RemainsUnitId::mint(101)
            {
                *at = DcInstant::from_micros(at.as_micros() + offset);
                *destination_digest = recipient;
            }
        }
        let world = provision_events(&payloads);
        let before = partition_bytes(&world.dir.join("ledger"));
        let (bytes, triage) = call_at(&world, &epoch, &["triage", "--focus", "custody"], 4);
        let snapshot = obj(obj(triage.data(), "context"), "custody_snapshot");
        let digest = text(snapshot, "state_digest_v2");
        assert_eq!(digest, world.expected.state_digest_v2().to_hex());
        assert!(seen.insert(digest.to_owned()));
        assert!(
            !std::str::from_utf8(&bytes)
                .unwrap()
                .contains(&private.to_hex())
        );
        assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
    }
}

#[test]
fn triage_and_next_surface_authenticated_custody_priorities_without_writing() {
    let world = provision_events(&events());
    let epoch = (1_700_000_000_i64 + 40 * 3600).to_string();
    let before = partition_bytes(&world.dir.join("ledger"));
    let (bytes, triage) = call_at(&world, &epoch, &["triage", "--focus", "custody"], 4);
    let (repeat, _) = call_at(&world, &epoch, &["triage", "--focus", "custody"], 4);
    assert_eq!(bytes, repeat);
    for name in [
        "custody_unknown",
        "identity_discrepancies",
        "clock_breaches",
        "clocks_due_24h",
    ] {
        let source = source(&triage, name);
        assert_eq!(text(source, "state"), "live");
        assert_eq!(text(source, "items_count"), "1");
        assert_eq!(text(source, "backing_verb"), "case show");
    }
    assert_eq!(text(source(&triage, "open_interlocks"), "items_count"), "2");
    let evidence = obj(obj(triage.data(), "context"), "custody_snapshot");
    assert_eq!(
        text(evidence, "state_digest"),
        world.expected.state_digest().to_hex()
    );
    assert_eq!(
        text(evidence, "state_digest_v2"),
        world.expected.state_digest_v2().to_hex()
    );
    assert_eq!(arr(evidence, "heads").len(), 6);
    let (_, ledger) = call_at(&world, &epoch, &["ledger", "head"], 0);
    let mut cells = std::collections::BTreeSet::new();
    for row in arr(evidence, "heads").iter().map(item) {
        let cell = text(row, "cell");
        assert!(cells.insert(cell));
        if let Some(head) = ledger.anchor().heads.iter().find(|h| h.cell == cell) {
            assert_eq!(text(row, "seq"), head.seq.to_string());
            assert_eq!(text(row, "digest"), head.digest);
        } else {
            assert!(
                arr(ledger.data(), "empty_cells")
                    .iter()
                    .any(|v| v.as_str() == Some(cell))
            );
            assert_eq!(row.get("seq"), Some(&JsonValue::Null));
            assert_eq!(row.get("digest"), Some(&JsonValue::Null));
        }
    }
    assert_eq!(cells.len(), KEYS.len());
    assert_eq!(arr(ledger.data(), "empty_cells").len(), 3);
    let priorities = arr(item(&arr(triage.data(), "next_actions")[0]), "items");
    assert_eq!(text(item(&priorities[0]), "id"), "transfer-U-104");
    assert_eq!(text(item(&priorities[0]), "time_left_s"), "-3600");
    assert_eq!(text(item(&priorities[1]), "id"), "holding-U-103");
    assert_eq!(text(item(&priorities[1]), "time_left_s"), "7200");
    assert!(text(item(&priorities[1]), "clock").contains("estimated"));
    assert!(text(item(&priorities[1]), "why").contains("governing rule"));
    assert_eq!(text(item(&priorities[2]), "source"), "custody_unknown");
    assert_eq!(
        text(item(&priorities[3]), "source"),
        "identity_discrepancies"
    );

    let (_, next) = call_at(&world, &epoch, &["next", "--count", "4"], 4);
    let data = obj(next.data(), "next");
    assert_eq!(text(data, "reserved_acts_proposed"), "0");
    let cases: Vec<_> = arr(data, "moves")
        .iter()
        .map(|value| {
            let value = item(value);
            assert_eq!(text(value, "verb"), "case show");
            assert_eq!(text(value, "kind"), "read");
            arr(value, "argv")[0].as_str().unwrap()
        })
        .collect();
    assert_eq!(cases, ["C-1-4", "C-1-3", "C-1-1", "C-1-2"]);
    let transfer = assert_pending_transfer(
        &world,
        &epoch,
        cases[0],
        "U-104",
        time(31),
        time(39),
        DeadlineState::Breached,
    );
    assert_eq!(transfer.deadlines().len(), 1);
    let unit = item(&arr(obj(transfer.data(), "custody"), "units")[0]);
    assert_eq!(text(unit, "environment"), "Refrigerated");
    assert_eq!(unit.get("holding_clock"), Some(&JsonValue::Null));
    for case in &cases[1..] {
        let (_, case) = call_at(&world, &epoch, &["case", "show", case], 0);
        for unit in arr(obj(case.data(), "custody"), "units") {
            assert!(item(unit).get("pending_transfer").is_none());
        }
    }
    let (_, gym) = call_at(&world, &epoch, &["triage", "--focus", "gym"], 4);
    assert!(obj(gym.data(), "context").get("custody_snapshot").is_none());
    assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
    assert!(
        !std::str::from_utf8(&bytes)
            .unwrap()
            .contains("licensed_director")
    );
    let trace = fs::read_to_string(world.dir.join("custody-reads.jsonl")).unwrap();
    for line in trace.lines().filter(|l| {
        l.contains("triage_rank")
            || l.contains("next_screen")
            || l.contains("custody_read_decision")
    }) {
        assert!(!line.contains(TENANT) && !line.contains("C-1-") && !line.contains("U-10"));
        assert!(!line.contains("licensed_director") && !line.contains("receiving_director"));
    }
}

#[test]
fn ambient_transfer_keeps_both_clocks_until_received_or_explicitly_expired() {
    let mut events = events();
    let projection = replay(&events);
    let unit = RemainsUnitId::mint(103);
    let ambient = &projection.units[&unit];
    let (holder, location) = settled(&ambient.custody).expect("ambient unit starts in custody");
    assert!(!location.refrigerated);
    let given = DcInstant::from_micros(time(34).as_micros() + 123);
    let due = time(41);
    let receiver = RoleId::mint("receiving_director").unwrap();
    let occurrence = OccurrenceId::mint(103);
    events.push(RegisterPayload::Custody(CustodyEvent::RecordGiveLeg {
        leg_id: CustodyLegId::mint(103),
        occurrence,
        unit,
        from_holder: holder.clone(),
        to_holder: receiver.clone(),
        tag: ambient.tag,
        from_location: location,
        at: given,
        countersign_by: due,
    }));
    let world = provision_events(&events);
    let before = partition_bytes(&world.dir.join("ledger"));
    let epoch = due.as_micros() / 1_000_000;
    for (left, state, source) in [
        (1, DeadlineState::Known, "clocks_due_24h"),
        (0, DeadlineState::Known, "clocks_due_24h"),
        (-1, DeadlineState::Breached, "clock_breaches"),
    ] {
        let now = (epoch - left).to_string();
        let (_, triage) = call_at(&world, &now, &["triage", "--focus", "custody"], 4);
        let row = priority(&triage, "transfer-U-103");
        assert_eq!(text(row, "time_left_s"), left.to_string());
        assert_eq!(text(row, "source"), source);
        let case = assert_pending_transfer(&world, &now, "C-1-3", "U-103", given, due, state);
        assert_eq!(case.deadlines().len(), 2);
        let holding = case
            .deadlines()
            .iter()
            .find(|d| d.kind == "HoldingClock")
            .unwrap();
        assert_eq!(
            (holding.due, holding.state),
            (time(42), DeadlineState::Estimated)
        );
    }
    assert_eq!(partition_bytes(&world.dir.join("ledger")), before);

    // Fork the same prefix. Both endings keep the original ambient exposure.
    let received = CustodyEvent::RecordReceiveLeg {
        leg_id: CustodyLegId::mint(203),
        occurrence,
        unit,
        receiver_holder: receiver,
        tag: ambient.tag,
        to_location: location,
        at: due,
    };
    let expired = CustodyEvent::MarkTransferExpired {
        unit,
        discrepancy_id: DiscrepancyId::mint(405),
        at: DcInstant::from_micros(due.as_micros() + 1),
    };
    for (event, state) in [(received, "InCustody"), (expired, "CustodyUnknown")] {
        let mut branch = events.clone();
        branch.push(RegisterPayload::Custody(event));
        let world = provision_events(&branch);
        let before = partition_bytes(&world.dir.join("ledger"));
        let now = (epoch + 1).to_string();
        let (_, case) = call_at(&world, &now, &["case", "show", "C-1-3"], 0);
        let row = item(&arr(obj(case.data(), "custody"), "units")[0]);
        assert_eq!(text(row, "state"), state);
        assert!(row.get("pending_transfer").is_none());
        if state == "InCustody" {
            assert_eq!(text(row, "holder"), "receiving_director");
        } else {
            assert_eq!(row.get("holder"), Some(&JsonValue::Null));
        }
        assert_eq!(case.deadlines().len(), 1);
        assert_eq!(case.deadlines()[0].kind, "HoldingClock");
        assert_eq!(case.deadlines()[0].due, time(42));
        let (_, snapshot) = call_at(&world, &now, &["ops", "snapshot"], 0);
        assert_eq!(snapshot.deadlines().len(), 2);
        assert_eq!(snapshot.deadlines()[0].subject, "U-104");
        assert_eq!(snapshot.deadlines()[0].kind, "CustodyCountersignature");
        assert_eq!(&snapshot.deadlines()[1..], case.deadlines());
        let (triage, _) = call_at(&world, &now, &["triage", "--focus", "custody"], 4);
        assert!(
            !std::str::from_utf8(&triage)
                .unwrap()
                .contains("transfer-U-103")
        );
        assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
    }
}

#[test]
fn closed_incidents_disappear_and_corrupt_evidence_is_never_empty_live_data() {
    let mut events = events();
    for (id, unit) in [(401, 101), (402, 102)] {
        events.push(RegisterPayload::Custody(CustodyEvent::CloseDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(id),
            unit: RemainsUnitId::mint(unit),
            restored_holder: None,
            restored_location: None,
            act_ref: Digest32::blake3(b"synthetic-closure"),
            at: time(34),
        }));
    }
    let world = provision_events(&events);
    let epoch = (1_700_000_000_i64 + 40 * 3600).to_string();
    let (_, triage) = call_at(&world, &epoch, &["triage", "--focus", "custody"], 4);
    for name in ["custody_unknown", "identity_discrepancies"] {
        assert_eq!(text(source(&triage, name), "state"), "live");
        assert_eq!(text(source(&triage, name), "items_count"), "0");
    }
    // Change only the test key file. Journal bytes remain intact and must fail authentication.
    let wrong_keys: String = KEYS
        .iter()
        .map(|(_, name, _)| format!("{name} = \"{}\"\n", "ff".repeat(32)))
        .collect();
    fs::write(world.dir.join("keys.toml"), wrong_keys).unwrap();
    let before = partition_bytes(&world.dir.join("ledger"));
    let (_, triage) = call_at(&world, &epoch, &["triage", "--focus", "custody"], 4);
    for name in [
        "custody_unknown",
        "identity_discrepancies",
        "clock_breaches",
        "clocks_due_24h",
        "open_interlocks",
    ] {
        assert_eq!(text(source(&triage, name), "state"), "unavailable");
        assert!(text(source(&triage, name), "reason").contains("did not authenticate"));
        let reason = text(source(&triage, name), "reason");
        assert!(reason.contains("FDCARE-REF-235"));
        assert!(!reason.contains("keys.toml") && !reason.contains(&"ff".repeat(32)));
    }
    assert!(case_links(&triage).is_empty());
    assert!(
        obj(triage.data(), "context")
            .get("custody_snapshot")
            .is_none()
    );
    assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
}

#[test]
fn unknown_custody_and_reconciliation_retain_the_original_holding_deadline() {
    let assert_case_clock = |case: &Envelope, expected_state: &str| {
        let unit = arr(obj(case.data(), "custody"), "units").iter().map(item)
            .find(|unit| text(unit, "unit") == "U-103").expect("case includes its remains unit");
        assert_eq!(text(unit, "state"), expected_state);
        if expected_state == "CustodyUnknown" {
            for field in ["holder", "site", "bay", "environment"] {
                assert_eq!(unit.get(field), Some(&JsonValue::Null), "unknown custody: {field}");
            }
        }
        let clock = obj(unit, "holding_clock");
        assert_eq!(parse_dc_instant_rfc3339(text(clock, "since"), "since").unwrap(), time(18));
        assert_eq!(
            parse_dc_instant_rfc3339(text(clock, "due_at_default_limit"), "due").unwrap(),
            time(42),
        );
        assert_eq!(text(clock, "due_state"), "Estimated");
        assert_eq!(case.deadlines().len(), 1);
        let deadline = &case.deadlines()[0];
        assert_eq!(deadline.subject, "C-1-3");
        assert_eq!(deadline.kind, "HoldingClock");
        assert_eq!(deadline.due, time(42));
        assert_eq!(deadline.state, DeadlineState::Estimated);
    };
    let mut events = events();
    events.push(RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy {
        discrepancy_id: DiscrepancyId::mint(403),
        kind: DiscrepancyKind::RestoreGap,
        unit: RemainsUnitId::mint(103),
        at: time(40),
    }));
    let unknown = provision_events(&events);
    let before = partition_bytes(&unknown.dir.join("ledger"));
    let (_, triage) = call_at(
        &unknown, &(time(41).as_micros() / 1_000_000).to_string(),
        &["triage", "--focus", "custody"], 4,
    );
    assert_eq!(text(priority(&triage, "U-103"), "source"), "custody_unknown");
    let holding = priority(&triage, "holding-U-103");
    assert_eq!(text(holding, "source"), "clocks_due_24h");
    assert_eq!(text(holding, "time_left_s"), "3600");
    assert!(text(holding, "clock").contains("estimated"));
    let (_, case) = call_at(
        &unknown, &(time(41).as_micros() / 1_000_000).to_string(),
        &["case", "show", "C-1-3"], 0,
    );
    assert_case_clock(&case, "CustodyUnknown");
    let (_, snapshot) = call_at(
        &unknown, &(time(41).as_micros() / 1_000_000).to_string(),
        &["ops", "snapshot"], 0,
    );
    assert_eq!(text(obj(obj(snapshot.data(), "snapshot"), "clocks"), "running"), "1");
    let (_, pending) = call_at(
        &unknown,
        &(time(41).as_micros() / 1_000_000).to_string(),
        &["case", "show", "C-1-4"],
        0,
    );
    assert_eq!(pending.deadlines().len(), 1);
    assert_eq!(pending.deadlines()[0].subject, "U-104");
    assert_eq!(
        snapshot.deadlines(),
        [pending.deadlines(), case.deadlines()].concat()
    );
    assert_eq!(partition_bytes(&unknown.dir.join("ledger")), before);

    events.push(RegisterPayload::Custody(CustodyEvent::CloseDiscrepancy {
        discrepancy_id: DiscrepancyId::mint(403),
        unit: RemainsUnitId::mint(103),
        restored_holder: None,
        restored_location: None,
        act_ref: Digest32::blake3(b"synthetic-performed-reconciliation"),
        at: time(43),
    }));
    let reconciled = provision_events(&events);
    let before = partition_bytes(&reconciled.dir.join("ledger"));
    let (_, triage) = call_at(
        &reconciled, &(time(44).as_micros() / 1_000_000).to_string(),
        &["triage", "--focus", "custody"], 4,
    );
    assert_eq!(text(source(&triage, "custody_unknown"), "items_count"), "1");
    let holding = priority(&triage, "holding-U-103");
    assert_eq!(text(holding, "source"), "clock_breaches");
    assert_eq!(text(holding, "time_left_s"), "-7200");
    assert_eq!(text(holding, "clock"), "recorded Sim holding breach");
    // The other breach belongs to U-104's separate transfer. A retained
    // breach and the running clock on U-103 must not count twice.
    assert_eq!(text(source(&triage, "clock_breaches"), "items_count"), "2");
    assert_eq!(
        text(priority(&triage, "transfer-U-104"), "source"),
        "clock_breaches"
    );
    let (_, case) = call_at(
        &reconciled, &(time(44).as_micros() / 1_000_000).to_string(),
        &["case", "show", "C-1-3"], 0,
    );
    assert_case_clock(&case, "InCustody");
    assert_eq!(partition_bytes(&reconciled.dir.join("ledger")), before);
}

/// Execute the emitted command verbatim. Even a second process without FDCARE_WORLD
/// must select the same world and produce a verifiable JSON envelope.
fn follow(world: &World, epoch: &str, first: &Envelope, exit: i32) -> Envelope {
    let protected = first.page().unwrap().protected.as_ref().unwrap();
    let cmd = &protected.continuation;
    assert_eq!(first.next_actions()[0].command, *cmd);
    execute_action(world, epoch, first, cmd, exit)
}

pub(super) fn follow_rows(world: &World, epoch: &str, first: &Envelope, exit: i32) -> Envelope {
    let cursor = first
        .page()
        .unwrap()
        .list
        .as_ref()
        .unwrap()
        .next_cursor
        .as_deref()
        .unwrap();
    let cmd = first
        .next_actions()
        .iter()
        .map(|a| &a.command)
        .find(|c| {
            c.argv.windows(2).any(|pair| pair == ["--cursor", cursor])
                && !c.argv.iter().any(|flag| flag == "--protected-after")
        })
        .expect("the exact row continuation is runnable independently of the holds");
    execute_action(world, epoch, first, cmd, exit)
}

fn execute_action(
    world: &World,
    epoch: &str,
    first: &Envelope,
    cmd: &fdcare_core::refusal::CommandTemplate,
    exit: i32,
) -> Envelope {
    assert_eq!(cmd.verb, first.verb());
    run_action(world, epoch, cmd, exit)
}

fn run_action(
    world: &World,
    epoch: &str,
    cmd: &fdcare_core::refusal::CommandTemplate,
    exit: i32,
) -> Envelope {
    assert_eq!(cmd.program, "fdcare");
    let result = read_command(world, epoch)
        .env_remove("FDCARE_WORLD")
        .args(cmd.verb.split_whitespace())
        .args(&cmd.argv)
        .output()
        .unwrap();
    let stdout = std::str::from_utf8(&result.stdout).unwrap().trim();
    assert_eq!(result.status.code(), Some(exit), "{stdout}");
    assert!(stdout.len() <= MAX_ENVELOPE_BYTES);
    Envelope::decode_and_verify(
        stdout,
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap()
}

#[test]
fn custody_pages_recover_every_hold_and_reject_changed_evidence() {
    use fdcare_cli::envelope::ProtectedPager;

    let mut history = events();
    for id in 600..635 {
        history.push(RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(id),
            kind: DiscrepancyKind::IdentityMismatch,
            unit: RemainsUnitId::mint(102),
            at: time(34),
        }));
    }
    let world = provision_events(&history);
    let before = partition_bytes(&world.dir.join("ledger"));
    let cutoff = time(39).as_micros() / 1_000_000;
    let now = cutoff.to_string();
    let later = (cutoff + 1).to_string();
    let args = ["case", "show", "C-1-2"];
    let (bytes, first) = call_at(&world, &now, &args, 0);
    assert_eq!(bytes, call_at(&world, &now, &args, 0).0);
    assert!(first.to_canonical_json().len() <= MAX_ENVELOPE_BYTES);
    assert_eq!(first.holds().len(), 32);
    assert_eq!(
        first
            .page()
            .unwrap()
            .protected
            .as_ref()
            .unwrap()
            .holds_omitted,
        4
    );
    let last = follow(&world, &later, &first, 0);
    assert_eq!(last.holds().len(), 4);
    assert!(ProtectedPager::extract_next_cursor(&last).is_none());
    let ids = first.holds().iter().chain(last.holds()).map(|h| &h.id);
    let expected: Vec<_> = std::iter::once(402)
        .chain(600..635)
        .map(|n| format!("D-{n}"))
        .collect();
    assert!(ids.eq(&expected));
    let cursor = ProtectedPager::extract_next_cursor(&first).unwrap();
    for (target, token) in [("C-1-3", cursor), ("C-1-2", "untrusted-token-do-not-echo")] {
        let (out, bad) = call_at(
            &world,
            &now,
            &["case", "show", target, "--protected-after", token],
            2,
        );
        let (verb, argv, _) = refusal(&bad, 346);
        assert_eq!(verb, "case show");
        assert_eq!(argv, [target, "--world", WORLD, "--json"]);
        assert!(!std::str::from_utf8(&out).unwrap().contains(token));
    }
    let (_, snapshot) = call_at(&world, &now, &["ops", "snapshot"], 0);
    assert_eq!(snapshot.deadlines()[0].state, DeadlineState::Known);
    let tail = follow(&world, &now, &snapshot, 0);
    assert_eq!(snapshot.holds().len() + tail.holds().len(), 38);
    assert!(tail.deadlines().is_empty());
    // U-104 changes state one second later. Counts and ledger heads are unchanged.
    assert_eq!(
        refusal(&follow(&world, &later, &snapshot, 2), 346).0,
        "ops snapshot"
    );
    let (_, paged) = call_at(&world, &now, &["ops", "snapshot", "--limit", "1"], 0);
    let second = follow_rows(&world, &now, &paged, 0);
    assert_eq!(
        text(
            item(&arr(obj(second.data(), "snapshot"), "cases")[0]),
            "case"
        ),
        "C-1-2"
    );
    let protected_tail = follow(&world, &now, &second, 0);
    assert_eq!(protected_tail.data(), second.data());
    assert_eq!(protected_tail.holds(), tail.holds());
    assert_eq!(
        protected_tail.page().unwrap().list,
        second.page().unwrap().list
    );
    assert_eq!(
        refusal(&follow_rows(&world, &later, &paged, 2), 346).0,
        "ops snapshot"
    );
    // Replacing just the last omitted discrepancy also invalidates the cursor.
    let Some(RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy { discrepancy_id, .. })) =
        history.last_mut()
    else {
        panic!("last event is the omitted discrepancy")
    };
    *discrepancy_id = DiscrepancyId::mint(635);
    let changed = provision_events(&history);
    assert_eq!(
        refusal(&follow_rows(&changed, &now, &paged, 2), 346).0,
        "ops snapshot"
    );
    assert_eq!(
        refusal(&follow(&changed, &now, &first, 2), 346).0,
        "case show"
    );
    assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
}

#[test]
fn capacity_continuation_retains_the_normalized_class_filter() {
    let mut history = Vec::new();
    for ordinal in 1..=33_u8 {
        let n = u64::from(ordinal);
        let site = SiteId::mint(n);
        let provider_case = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(n));
        let decedent = TenantDecedentKey::derive_from_salt_and_nonce(&[0x49; 32], &[ordinal; 32]);
        history.push(RegisterPayload::Custody(
            CustodyEvent::RegisterCoolerCapacity {
                site,
                rated_bays: 1,
                at: time(0),
            },
        ));
        history.push(RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case,
            site,
            decedent,
            channel: CaseChannel::AtNeed,
            authorizing_role: RoleId::mint("authorizing_agent").unwrap(),
            opened_at: time(0),
        }));
        history.push(RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(n),
            unit: RemainsUnitId::mint(n),
            provider_case,
            decedent,
            form: RemainsForm::Part,
            tag: TagDigest::from_digest(Digest32::blake3(&n.to_le_bytes())),
            location: CustodyLocation {
                site,
                bay: ResourceId::mint(n),
                refrigerated: true,
            },
            holder: RoleId::mint("licensed_director").unwrap(),
            destination_digest: Some(Digest32::blake3(b"capacity-recipient")),
            stage1_act_ref: Digest32::blake3(&[ordinal]),
            at: time(0),
        }));
    }
    let world = provision_events(&history);
    let before = partition_bytes(&world.dir.join("ledger"));
    let now = (time(1).as_micros() / 1_000_000).to_string();
    let (_, first) = call_at(
        &world,
        &now,
        &["ops", "capacity", "show", "--class", "Cooler-Bay"],
        0,
    );
    assert_eq!(first.holds().len(), 32);
    let tail = follow(&world, &now, &first, 0);
    assert_eq!(
        text(obj(tail.data(), "capacity"), "class_filter"),
        "cooler-bay"
    );
    assert_eq!(tail.holds().len(), 1);
    let mut expected: Vec<_> = (1..=33).map(|id| format!("G-HOLD:S-{id}")).collect();
    expected.sort();
    assert!(
        first
            .holds()
            .iter()
            .chain(tail.holds())
            .map(|h| &h.id)
            .eq(&expected)
    );
    let token = fdcare_cli::envelope::ProtectedPager::extract_next_cursor(&first).unwrap();
    let (_, omitted) = call_at(
        &world,
        &now,
        &["ops", "capacity", "show", "--protected-after", token],
        2,
    );
    assert_eq!(refusal(&omitted, 346).0, "ops capacity show");
    let (_, paged) = call_at(
        &world,
        &now,
        &[
            "ops",
            "capacity",
            "show",
            "--class",
            "Cooler-Bay",
            "--limit",
            "32",
        ],
        0,
    );
    let second = follow_rows(&world, &now, &paged, 0);
    let capacity = obj(second.data(), "capacity");
    assert_eq!(text(capacity, "class_filter"), "cooler-bay");
    assert_eq!(text(capacity, "sites_total"), "33");
    assert_eq!(text(capacity, "full_sites"), "33");
    assert_eq!(arr(capacity, "sites").len(), 1);
    assert_eq!(text(item(&arr(capacity, "sites")[0]), "site"), "S-33");
    assert_eq!(follow(&world, &now, &second, 0).data(), second.data());
    let cursor = paged
        .page()
        .unwrap()
        .list
        .as_ref()
        .unwrap()
        .next_cursor
        .as_deref()
        .unwrap();
    let (_, changed) = call_at(
        &world,
        &now,
        &[
            "ops", "capacity", "show", "--limit", "32", "--cursor", cursor,
        ],
        2,
    );
    assert_eq!(refusal(&changed, 346).0, "ops capacity show");
    assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
}

pub(super) fn wide_history() -> Vec<RegisterPayload> {
    let mut history = Vec::new();
    let case_id = |n| ProviderCaseId::new(OperatorId::mint(9), CaseId::mint(n));
    let key = |n| TenantDecedentKey::derive_from_salt_and_nonce(&[0x75; 32], &[n; 32]);
    for ordinal in (1..=65_u8).rev() {
        let n = u64::from(ordinal);
        history.push(RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: case_id(n),
            site: SiteId::mint(n),
            decedent: key(ordinal),
            channel: CaseChannel::AtNeed,
            authorizing_role: RoleId::mint("authorizing_agent").unwrap(),
            opened_at: time(0),
        }));
    }
    for n in 1..=65_u64 {
        history.push(RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(n),
            unit: RemainsUnitId::mint(n),
            provider_case: case_id(65),
            decedent: key(65),
            form: RemainsForm::Part,
            tag: TagDigest::from_digest(Digest32::blake3(&n.to_le_bytes())),
            location: CustodyLocation {
                site: SiteId::mint(65),
                bay: ResourceId::mint(n),
                refrigerated: false,
            },
            holder: RoleId::mint("licensed_director").unwrap(),
            destination_digest: None,
            stage1_act_ref: Digest32::blake3(&n.to_le_bytes()),
            at: time(1),
        }));
    }
    history
}

#[test]
fn snapshot_discovers_the_65th_case_and_every_unit_and_site() {
    let history = wide_history();
    let world = provision_events(&history);
    let before = partition_bytes(&world.dir.join("ledger"));
    let now = (time(2).as_micros() / 1_000_000).to_string();
    let (raw, mut page) = call_at(&world, &now, &["ops", "snapshot"], 0);
    assert_eq!(raw, call_at(&world, &now, &["ops", "snapshot"], 0).0);
    let mut cases = Vec::new();
    let mut sites = Vec::new();
    loop {
        assert!(page.to_canonical_json().len() <= MAX_ENVELOPE_BYTES);
        let snapshot = obj(page.data(), "snapshot");
        assert_eq!(text(obj(snapshot, "counts"), "cases"), "65");
        assert_eq!(text(snapshot, "sites_total"), "65");
        assert!(page.warnings().iter().any(|warning| {
            warning.code == "NO_RATED_CAPACITY" && warning.message.starts_with("65 sites ")
        }));
        let rows = arr(snapshot, "cases");
        assert_eq!(text(snapshot, "cases_listed"), rows.len().to_string());
        let listed = arr(snapshot, "sites");
        assert!(!rows.is_empty() || !listed.is_empty());
        cases.extend(rows.iter().map(|r| text(item(r), "case").to_owned()));
        sites.extend(listed.iter().map(|r| text(item(r), "site").to_owned()));
        assert!(cases.len() + sites.len() <= 130);
        let list = page.page().unwrap().list.as_ref().unwrap();
        assert_eq!(list.truncated, list.next_cursor.is_some());
        if !list.truncated {
            break;
        }
        page = follow_rows(&world, &now, &page, 0);
    }
    assert_eq!(
        cases,
        (1..=65).map(|n| format!("C-9-{n}")).collect::<Vec<_>>()
    );
    assert_eq!(
        sites,
        (1..=65).map(|n| format!("S-{n}")).collect::<Vec<_>>()
    );
    let last = cases.last().unwrap();
    let (_, mut page) = call_at(&world, &now, &["case", "show", last, "--limit", "1000"], 0);
    let mut units = Vec::new();
    loop {
        assert!(page.to_canonical_json().len() <= MAX_ENVELOPE_BYTES);
        assert_eq!(text(obj(page.data(), "case"), "units"), "65");
        let rows = arr(obj(page.data(), "custody"), "units");
        assert!(!rows.is_empty());
        units.extend(rows.iter().map(|r| text(item(r), "unit").to_owned()));
        assert!(units.len() <= 65);
        if page
            .page()
            .unwrap()
            .list
            .as_ref()
            .unwrap()
            .next_cursor
            .is_none()
        {
            break;
        }
        page = follow_rows(&world, &now, &page, 0);
    }
    assert_eq!(
        units,
        (1..=65).map(|n| format!("U-{n}")).collect::<Vec<_>>()
    );
    // The protected list still describes the full case on its last ordinary page.
    let middle = follow(&world, &now, &page, 0);
    let tail = follow(&world, &now, &middle, 0);
    assert_eq!(tail.data(), page.data());
    assert_eq!(
        page.deadlines().len() + middle.deadlines().len() + tail.deadlines().len(),
        65
    );
    assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
}

fn alert_history() -> Vec<RegisterPayload> {
    let mut history = wide_history();
    // Same numeric case, another provider. U-0 must not push U-16 and
    // U-32 off the ends of their provider's first two pages.
    let other = ProviderCaseId::new(OperatorId::mint(8), CaseId::mint(65));
    let decedent = TenantDecedentKey::derive_from_salt_and_nonce(&[0x75; 32], &[99; 32]);
    history.push(RegisterPayload::Case(CaseEvent::OpenEpisode {
        provider_case: other,
        site: SiteId::mint(99),
        decedent,
        channel: CaseChannel::AtNeed,
        authorizing_role: RoleId::mint("authorizing_agent").unwrap(),
        opened_at: time(0),
    }));
    history.push(RegisterPayload::Custody(CustodyEvent::IntakeUnit {
        event_id: LineageEventId::mint(99),
        unit: RemainsUnitId::mint(0),
        provider_case: other,
        decedent,
        form: RemainsForm::Part,
        tag: TagDigest::from_digest(Digest32::blake3(b"other-tag")),
        location: CustodyLocation {
            site: SiteId::mint(99),
            bay: ResourceId::mint(99),
            refrigerated: false,
        },
        holder: RoleId::mint("licensed_director").unwrap(),
        destination_digest: None,
        stage1_act_ref: Digest32::blake3(b"other-intake"),
        at: time(1),
    }));
    history.sort_by_key(event_micros);
    let projection = replay(&history);
    let unit = &projection.units[&RemainsUnitId::mint(65)];
    let (holder, location) = settled(&unit.custody).unwrap();
    history.push(RegisterPayload::Custody(CustodyEvent::RecordGiveLeg {
        leg_id: CustodyLegId::mint(65),
        occurrence: OccurrenceId::mint(65),
        unit: unit.unit,
        from_holder: holder.clone(),
        to_holder: RoleId::mint("receiving_director").unwrap(),
        tag: unit.tag,
        from_location: location,
        countersign_by: time(4),
        at: time(2),
    }));
    for (id, kind) in [
        (16, DiscrepancyKind::RestoreGap),
        (32, DiscrepancyKind::IdentityMismatch),
    ] {
        history.push(RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(id),
            kind,
            unit: RemainsUnitId::mint(id),
            at: time(2),
        }));
    }
    history.push(RegisterPayload::Custody(CustodyEvent::OpenObjection {
        objection_id: ObjectionId::mint(41),
        provider_case: ProviderCaseId::new(OperatorId::mint(9), CaseId::mint(1)),
        at: time(2),
    }));
    history
}

fn case_links(env: &Envelope) -> Vec<&fdcare_core::refusal::CommandTemplate> {
    env.next_actions()
        .iter()
        .map(|action| &action.command)
        .filter(|cmd| cmd.verb == "case show")
        .collect()
}

#[test]
fn snapshot_pins_a_single_unit_handoff_through_the_inclusive_cutoff() {
    let mut history = events();
    let world = provision_events(&history);
    let before = partition_bytes(&world.dir.join("ledger"));
    let cutoff = time(39).as_micros() / 1_000_000;
    let now = (cutoff - 1).to_string();
    let (_, snapshot) = call_at(&world, &now, &["ops", "snapshot"], 0);
    let (_, triage) = call_at(&world, &now, &["triage", "--focus", "custody"], 4);
    let cmd = &snapshot.next_actions()[0].command;
    assert_eq!(case_links(&snapshot), [cmd]);
    assert!(case_links(&triage).contains(&cmd));
    for at in [&now, &cutoff.to_string()] {
        let case = run_action(&world, at, cmd, 0);
        assert_eq!(case.anchor().heads, snapshot.anchor().heads);
        let units = arr(obj(case.data(), "custody"), "units");
        assert_eq!(units.len(), 1);
        assert_eq!(text(item(&units[0]), "unit"), "U-104");
        assert_eq!(case.deadlines()[0].state, DeadlineState::Known);
        assert_eq!(case.deadlines()[0].due, time(39));
    }

    for offset in [-2, 1] {
        let at = (cutoff + offset).to_string();
        let bad = run_action(&world, &at, cmd, 2);
        let (verb, argv, _) = refusal(&bad, 346);
        assert_eq!(verb, "case show");
        assert_eq!(argv, ["C-1-4", "--world", WORLD, "--json"]);
        let fix = bad.refusal().unwrap().fix_cmd.as_ref().unwrap();
        let case = run_action(&world, &at, fix, 0);
        assert_eq!(
            case.deadlines()[0].state,
            if offset > 0 {
                DeadlineState::Breached
            } else {
                DeadlineState::Known
            }
        );
    }

    // The transfer and its due state are identical, but the register changed.
    history.push(RegisterPayload::Custody(CustodyEvent::OpenObjection {
        objection_id: ObjectionId::mint(502),
        provider_case: ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(2)),
        at: time(34),
    }));
    let changed = provision_events(&history);
    let other = partition_bytes(&changed.dir.join("ledger"));
    refusal(&run_action(&changed, &now, cmd, 2), 346);
    assert_eq!(partition_bytes(&changed.dir.join("ledger")), other);
    assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
}

#[test]
fn custody_alerts_open_the_named_units_across_providers_and_both_page_axes() {
    let world = provision_events(&alert_history());
    let before = partition_bytes(&world.dir.join("ledger"));
    let now = (time(3).as_micros() / 1_000_000).to_string();
    let (_, triage) = call_at(&world, &now, &["triage", "--focus", "custody"], 4);
    let (_, next) = call_at(&world, &now, &["next", "--count", "7"], 4);
    let (_, snapshot) = call_at(&world, &now, &["ops", "snapshot"], 0);
    let links = case_links(&triage);
    assert_eq!(links.len(), 7);
    assert_eq!(links, case_links(&next));
    assert_eq!(case_links(&snapshot), [links[0]]);
    assert_eq!(
        text(priority(&triage, "transfer-U-65"), "command"),
        links[0].render_display()
    );
    assert_eq!(text(source(&triage, "clocks_due_24h"), "items_count"), "67");
    let mut by_unit = BTreeMap::new();
    for cmd in &links {
        assert!(cmd.argv.windows(2).any(|pair| pair == ["--world", WORLD]));
        let case = run_action(&world, &now, cmd, 0);
        let units = arr(obj(case.data(), "custody"), "units");
        if cmd.argv[0] == "C-9-1" {
            assert!(units.is_empty());
            assert_eq!(
                text(priority(&triage, "O-41"), "command"),
                cmd.render_display()
            );
        }
        for unit in units.iter().map(item) {
            let label = text(unit, "unit");
            assert_eq!(
                cmd.argv[0],
                if label == "U-0" { "C-8-65" } else { "C-9-65" }
            );
            assert!(by_unit.insert(label.to_owned(), *cmd).is_none());
        }
    }
    assert_eq!(by_unit.len(), 66);
    assert_eq!(by_unit["U-65"], links[0]);
    for (id, unit) in [("holding-U-1", "U-1"), ("U-16", "U-16"), ("D-32", "U-32")] {
        assert_eq!(
            text(priority(&triage, id), "command"),
            by_unit[unit].render_display()
        );
    }
    let first = run_action(&world, &now, by_unit["U-1"], 0);
    let second = follow_rows(&world, &now, &first, 0);
    assert_eq!(second, run_action(&world, &now, by_unit["U-32"], 0));
    let protected = follow(&world, &now, &first, 0);
    assert_eq!(
        obj(protected.data(), "custody"),
        obj(first.data(), "custody")
    );
    assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
}

#[test]
fn stale_case_alerts_refuse_and_restart_without_an_ambient_world() {
    let mut history = alert_history();
    let world = provision_events(&history);
    let before = partition_bytes(&world.dir.join("ledger"));
    let epoch = |hour| (time(hour).as_micros() / 1_000_000).to_string();
    let (_, next) = call_at(&world, &epoch(3), &["next", "--count", "7"], 4);
    let links = case_links(&next);
    let last = links[0];
    let first = *links
        .iter()
        .find(|cmd| cmd.argv[0] == "C-9-65" && cmd.argv.last().unwrap().ends_with(":0"))
        .unwrap();
    let due = run_action(&world, &epoch(4), last, 0);
    let rows = arr(obj(due.data(), "custody"), "units");
    assert_eq!(rows.len(), 1);
    assert_eq!(text(item(&rows[0]), "unit"), "U-65");
    assert_eq!(due.deadlines()[0].state, DeadlineState::Known);
    let late = (time(4).as_micros() / 1_000_000 + 1).to_string();
    for cmd in [first, last] {
        for at in [epoch(2), late.clone()] {
            let bad = run_action(&world, &at, cmd, 2);
            let (verb, argv, _) = refusal(&bad, 346);
            assert_eq!(verb, "case show");
            assert_eq!(argv, ["C-9-65", "--world", WORLD, "--json"]);
            run_action(
                &world,
                &at,
                bad.refusal().unwrap().fix_cmd.as_ref().unwrap(),
                0,
            );
        }
    }
    let (_, refreshed) = call_at(&world, &late, &["next"], 4);
    let overdue = run_action(&world, &late, case_links(&refreshed)[0], 0);
    assert_eq!(overdue.deadlines()[0].state, DeadlineState::Breached);
    let mut swapped = first.clone();
    swapped.argv[0] = "C-8-65".to_owned();
    assert_eq!(
        refusal(&run_action(&world, &epoch(3), &swapped, 2), 346).1[0],
        "C-8-65"
    );

    // A different register cut invalidates a link even when the same unit
    // is still in the same position and no deadline has changed state.
    history.push(RegisterPayload::Custody(CustodyEvent::OpenObjection {
        objection_id: ObjectionId::mint(42),
        provider_case: ProviderCaseId::new(OperatorId::mint(9), CaseId::mint(2)),
        at: time(3),
    }));
    let changed = provision_events(&history);
    refusal(&run_action(&changed, &epoch(3), last, 2), 346);
    let replacement = WorldDescriptor::new(
        WorldSelector::parse(WORLD).unwrap(),
        Digest32::blake3(b"rebound custody alert"),
    )
    .unwrap();
    fs::write(
        world.dir.join("catalog.toml"),
        WorldCatalog::new(vec![replacement]).unwrap().to_toml(),
    )
    .unwrap();
    refusal(&run_action(&world, &epoch(3), first, 2), 346);
    assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
}

#[test]
fn custody_list_cursors_refuse_bad_positions_clock_rewind_and_changed_selection() {
    let world = provision();
    let before = partition_bytes(&world.dir.join("ledger"));
    let args = ["ops", "snapshot", "--limit", "1"];
    let (_, first) = call(&world, &args, 0);
    let cursor = first
        .page()
        .unwrap()
        .list
        .as_ref()
        .unwrap()
        .next_cursor
        .as_deref()
        .unwrap();
    let altered = format!("{}:2", cursor.rsplit_once(':').unwrap().0);
    for bad in [
        vec!["--limit", "0"],
        vec!["--limit", "1001"],
        vec!["--limit", "+1"],
        vec!["--limit", "1", "--limit", "1"],
        vec!["--cursor", cursor, "--cursor", cursor],
        vec!["--limit", "2", "--cursor", cursor],
        vec!["--limit", "1", "--cursor", &altered],
        vec!["--cursor", "untrusted-token-do-not-echo"],
    ] {
        let mut cmd = vec!["ops", "snapshot"];
        cmd.extend(bad);
        let (out, rejected) = call(&world, &cmd, 2);
        let (verb, argv, _) = refusal(&rejected, 346);
        assert_eq!(verb, "ops snapshot");
        assert_eq!(argv, ["--world", WORLD, "--json"]);
        assert!(
            !std::str::from_utf8(&out)
                .unwrap()
                .contains("untrusted-token-do-not-echo")
        );
    }
    assert_eq!(
        refusal(&follow_rows(&world, "8639999", &first, 2), 346).0,
        "ops snapshot"
    );
    let second = follow_rows(&world, "8640001", &first, 0);
    assert_eq!(
        text(
            item(&arr(obj(second.data(), "snapshot"), "cases")[0]),
            "case"
        ),
        "C-1-2"
    );
    let (_, wrong) = call(
        &world,
        &[
            "ops", "capacity", "show", "--limit", "1", "--cursor", cursor,
        ],
        2,
    );
    assert_eq!(refusal(&wrong, 346).0, "ops capacity show");
    // Same world ID, tenant and register files. Only the selected bundle changed.
    let replacement = WorldDescriptor::new(
        WorldSelector::parse(WORLD).unwrap(),
        Digest32::blake3(b"updated bundle"),
    )
    .unwrap();
    let catalog = world.dir.join("updated-catalog.toml");
    fs::write(
        &catalog,
        WorldCatalog::new(vec![replacement]).unwrap().to_toml(),
    )
    .unwrap();
    let rebound = read_command(&world, EPOCH)
        .env("FDCARE_WORLD_CATALOG", &catalog)
        .args(args)
        .args(["--cursor", cursor, "--json"])
        .output()
        .unwrap();
    assert_eq!(rebound.status.code(), Some(2));
    let rejected = Envelope::decode_and_verify(
        std::str::from_utf8(&rebound.stdout).unwrap().trim(),
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap();
    let (verb, argv, _) = refusal(&rejected, 346);
    assert_eq!(verb, "ops snapshot");
    let restarted = read_command(&world, EPOCH)
        .env("FDCARE_WORLD_CATALOG", &catalog)
        .env_remove("FDCARE_WORLD")
        .args(verb.split_whitespace())
        .args(argv)
        .output()
        .unwrap();
    assert!(restarted.status.success());
    let plain = read_command(&world, EPOCH).args(args).output().unwrap();
    assert!(plain.status.success());
    let text = String::from_utf8(plain.stdout).unwrap();
    assert!(text.contains("C-1-1") && !text.contains("C-1-2"));
    assert!(text.contains(cursor));
    assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
}

fn dense_events(count: u8) -> Vec<RegisterPayload> {
    let site = SiteId::mint(10);
    let provider = OperatorId::mint(7_000_000_000_000_000_000);
    let mut events = vec![RegisterPayload::Custody(
        CustodyEvent::RegisterCoolerCapacity {
            site,
            rated_bays: u32::from(count),
            at: time(0),
        },
    )];
    for ordinal in 0..count {
        let n = u64::from(ordinal);
        let case = ProviderCaseId::new(provider, CaseId::mint(9_000_000_000_000_000_000 + n));
        let first_unit = 9_100_000_000_000_000_000 + 3 * n;
        let decedent = TenantDecedentKey::derive_from_salt_and_nonce(&[0x49; 32], &[ordinal; 32]);
        events.push(RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: case,
            site,
            decedent,
            channel: CaseChannel::AtNeed,
            authorizing_role: RoleId::mint("authorizing_agent").unwrap(),
            opened_at: time(0),
        }));
        // At hour 40 one holding clock is overdue and one is due in two hours.
        // The third unit's unknown custody began refrigerated, so its location
        // uncertainty cannot accidentally add another ambient deadline.
        for (offset, refrigerated, hour) in [(0, false, 0), (1, false, 18), (2, true, 0)] {
            let id = first_unit + offset;
            events.push(RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                event_id: LineageEventId::mint(id),
                unit: RemainsUnitId::mint(id),
                provider_case: case,
                decedent,
                form: RemainsForm::Part,
                tag: TagDigest::from_digest(Digest32::blake3(&id.to_le_bytes())),
                location: CustodyLocation { site, bay: ResourceId::mint(id), refrigerated },
                holder: RoleId::mint("licensed_director").unwrap(),
                destination_digest: Some(Digest32::blake3(b"dense-recipient")),
                stage1_act_ref: Digest32::blake3(b"dense-synthetic-stage1"),
                at: time(hour),
            }));
        }
        for (id, kind, unit, hour) in [
            (8_000_000_000_000_000_000 + n, DiscrepancyKind::IdentityMismatch, first_unit + 1, 19),
            (8_100_000_000_000_000_000 + n, DiscrepancyKind::RestoreGap, first_unit + 2, 20),
        ] {
            events.push(RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy {
                discrepancy_id: DiscrepancyId::mint(id), kind, unit: RemainsUnitId::mint(unit),
                at: time(hour),
            }));
        }
        events.push(RegisterPayload::Custody(CustodyEvent::OpenObjection {
            objection_id: ObjectionId::mint(8_200_000_000_000_000_000 + n),
            provider_case: case,
            at: time(21),
        }));
    }
    events.sort_by_key(event_micros);
    events
}

fn dense_baseline(slot: usize) -> ForecastRecord {
    let lane = Section10Lane::WonderProvisionalResidence;
    let author = Principal::new(PrincipalKind::Baseline, "seasonal-naive").unwrap();
    ForecastRecord {
        question: QuestionId::parse("q-triage-dense").unwrap(),
        slot: SlotId::parse(format!("dense-{slot}")).unwrap(),
        author: author.clone(),
        lane: lane.lane_id(),
        segment: SegmentKey {
            family: ModelFamilyId::mint("baseline-seasonal").unwrap(),
            estimand: "county-monthly-deaths".into(),
            lane: lane.lane_id(),
            region: "US-TX-48201".into(),
            horizon_days: 30,
            author,
        },
        measurand: MeasurandId::mint("deaths.provisional.residence").unwrap(),
        world: WorldKind::Sim,
        purpose: ForecastPurpose::Baseline { baseline_name: "seasonal-naive".into() },
        test_regime: TestRegime::SequentialEProcess,
        registration_rule: RegistrationRule::Strict,
        cutoff_rule: CutoffRule::StrictValidStart(time(30)),
        outcome_rule: lane.default_outcome_rule(),
        scoring_rule: ScoringRule::Brier,
        null_contract: NullContract {
            filtration: FiltrationSpec::conditional("F_{t-1}: prior releases").unwrap(),
            direction: NullDirection::AtMost { mu0_ppm: 500_000 },
            update_block: UpdateBlock::new("county-month", 1).unwrap(),
            loss_transform: LossTransform::bounded("brier-diff-scaled").unwrap(),
            lambda: LambdaRange::new(0, 500_000).unwrap(),
            scope: GuaranteeScope::SingleLane,
            allocation: ErrorAllocation::new(500, ErrorAllocationMethod::SingleTest).unwrap(),
        },
        required_baselines: vec![],
        min_resolved_epochs_for_precision: 1,
        min_clusters_for_precision: 1,
        distribution: ForecastDistribution::categorical_ppm(vec![500_000, 500_000]).unwrap(),
        registered_at: time(1),
        code_digest: Digest32::blake3(b"dense-model"),
        config_digest: Digest32::blake3(b"dense-config"),
    }
}

fn dense_world() -> World {
    let dir = sandbox();
    let selector = WorldSelector::parse(WORLD).unwrap();
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"triage-dense-world")).unwrap(),
    ]).unwrap();
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).unwrap();
    let cells: Vec<_> = KEYS.into_iter().chain([(CellId::Forecast, "forecast", 0x67)]).collect();
    let keys = cells.iter().map(|&(cell, _, byte)| (cell, CellMacKey::from_bytes([byte; 32]))).collect();
    let key_file: String = cells.iter()
        .map(|&(_, name, byte)| format!("{name} = \"{}\"\n", format!("{byte:02x}").repeat(32)))
        .collect();
    fs::write(dir.join("keys.toml"), key_file).unwrap();
    let tenant = TenantId::mint(TENANT).unwrap();
    let mut store = FilesystemStore::create(
        &dir.join("ledger"), StoreIdentity::new(selector.world().clone(), tenant.clone()), keys,
    ).unwrap();
    let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant, 1);
    let mut expected = WorldRegisterProjection::new();
    for (step, event) in dense_events(16).iter().enumerate() {
        engine.commit_event(
            &mut store, OperationId::from_seed_and_step(56, u64::try_from(step).unwrap()), event,
            RecordTime::new(event_micros(event), "dense_triage_clock", 0).unwrap(),
            &mut NoopTraceSink,
        ).unwrap();
        expected.apply_payload(event, &mut NoopRegisterTraceSink).unwrap();
    }
    let mut forecasts = ForecastRegistry::new(WorldKind::Sim);
    let mut writer = LedgerWriter::open(
        &mut store, WorldKind::Sim, CellId::Forecast, 1, &mut NoopTraceSink,
    ).unwrap();
    for slot in 0..16 {
        forecasts.register(
            &mut store, &mut writer, dense_baseline(slot), None,
            RecordTime::new(time(1).as_micros(), "dense_triage_clock", 0).unwrap(),
            &mut NoopTraceSink,
        ).unwrap();
    }
    writer.close(&mut store).unwrap();
    drop(store);
    World { dir, expected }
}

#[test]
fn next_keeps_a_ranked_executable_prefix_when_fifty_case_links_exceed_the_budget() {
    let world = provision_events(&dense_events(50));
    let epoch = (time(40).as_micros() / 1_000_000).to_string();
    let before = partition_bytes(&world.dir.join("ledger"));
    let args = ["next", "--count", "50"];
    let (raw, next) = call_at(&world, &epoch, &args, 4);
    assert_eq!(raw, call_at(&world, &epoch, &args, 4).0);
    assert!(next.to_canonical_json().len() <= MAX_ENVELOPE_BYTES);
    let data = obj(next.data(), "next");
    let moves = arr(data, "moves");
    let omitted: usize = text(data, "moves_omitted").parse().unwrap();
    assert!(omitted > 0 && !moves.is_empty());
    assert_eq!(moves.len() + omitted, 50);
    assert_eq!(moves.len(), next.next_actions().len());
    assert_eq!(text(data, "count"), "50");
    assert_eq!(text(data, "reserved_acts_proposed"), "0");
    for (rank, (row, action)) in moves.iter().map(item).zip(next.next_actions()).enumerate() {
        let cmd = &action.command;
        assert_eq!(text(row, "rank"), (rank + 1).to_string());
        assert_eq!(text(row, "command"), cmd.render_display());
        assert_eq!(cmd.verb, "case show");
        assert_eq!(
            cmd.argv[0],
            format!(
                "C-7000000000000000000-{}",
                9_000_000_000_000_000_000_u64 + rank as u64
            )
        );
        let argv = arr(row, "argv").iter().map(|s| s.as_str().unwrap());
        assert!(argv.eq(cmd.argv.iter().map(String::as_str)));
    }
    let cmd = &next.next_actions().last().unwrap().command;
    let last = run_action(&world, &epoch, cmd, 0);
    assert_eq!(arr(obj(last.data(), "custody"), "units").len(), 3);
    assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
}

#[test]
fn dense_custody_and_forecast_queues_fit_without_hiding_sources_or_losing_counts() {
    let world = dense_world();
    let epoch = (1_700_000_000_i64 + 40 * 3600).to_string();
    let before = partition_bytes(&world.dir.join("ledger"));
    let (bytes, triage) = call_at(&world, &epoch, &["triage"], 4);
    let (repeat, _) = call_at(&world, &epoch, &["triage"], 4);
    assert_eq!(bytes, repeat);
    assert!(triage.refusal().is_none());
    assert!(triage.to_canonical_json().len() <= MAX_ENVELOPE_BYTES);
    let tiers = arr(triage.data(), "next_actions");
    assert_eq!(tiers.len(), 5);
    assert_eq!(tiers.iter().map(|t| arr(item(t), "sources").len()).sum::<usize>(), 17);
    let mut shown = BTreeMap::new();
    let mut total_listed = 0;
    for (index, tier) in tiers.iter().map(item).enumerate() {
        assert_eq!(text(tier, "tier"), (index + 1).to_string());
        let rows = arr(tier, "items");
        let total: usize = text(tier, "items_count").parse().unwrap();
        let omitted: usize = text(tier, "items_omitted").parse().unwrap();
        assert_eq!(rows.len() + omitted, total);
        assert_eq!(total, match index { 0 => 64, 4 => 48, _ => 0 });
        let mut clocks = Vec::new();
        for row in rows.iter().map(item) {
            *shown.entry(text(row, "source")).or_insert(0) += 1;
            let left = row.get("time_left_s").unwrap().as_str()
                .map(|s| s.parse::<i64>().unwrap());
            clocks.push((left.is_none(), left));
        }
        assert!(clocks.windows(2).all(|pair| pair[0] <= pair[1]));
        total_listed += rows.len();
    }
    assert!(total_listed < 96, "the shared byte budget must trim beyond each source's 16-row cap");
    for (name, expected_count) in [
        ("custody_unknown", 16), ("identity_discrepancies", 16),
        ("clock_breaches", 16), ("clocks_due_24h", 16),
        ("open_interlocks", 32), ("due_forecasts", 16),
    ] {
        let row = source(&triage, name);
        assert_eq!(text(row, "state"), "live");
        assert_eq!(text(row, "items_count"), expected_count.to_string());
        let listed = shown.get(name).copied().unwrap_or(0);
        assert!(listed > 0, "a lower-ranked source must remain represented: {name}");
        let omitted = row.get("items_omitted").map_or(0, |v| v.as_str().unwrap().parse::<usize>().unwrap());
        assert_eq!(listed + omitted, expected_count);
    }
    assert_eq!(
        text(obj(obj(triage.data(), "context"), "custody_snapshot"), "state_digest"),
        world.expected.state_digest().to_hex(),
    );
    assert_eq!(
        text(
            obj(obj(triage.data(), "context"), "custody_snapshot"),
            "state_digest_v2"
        ),
        world.expected.state_digest_v2().to_hex(),
    );
    // A full top-eight custody queue must still link to all due forecasts.
    let cmd = triage
        .next_actions()
        .iter()
        .map(|a| &a.command)
        .find(|c| c.verb == "forecast due")
        .expect("missing queue drill-down");
    let result = read_command(&world, &epoch)
        .env_remove("FDCARE_WORLD")
        .args(cmd.verb.split_whitespace())
        .args(&cmd.argv)
        .output()
        .unwrap();
    assert!(result.status.success());
    let queue = Envelope::decode_and_verify(
        std::str::from_utf8(&result.stdout).unwrap().trim(),
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap();
    assert_eq!(arr(queue.data(), "registrations").len(), 16);
    assert_eq!(
        queue.anchor().as_of.as_deref(),
        Some(text(obj(triage.data(), "context"), "forecast_as_of"))
    );
    assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
}
