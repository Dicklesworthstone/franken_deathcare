//! `case board` (BD-058, plan §28.8) through the built binary, over the triage fixture: a transfer
//! that ran out, a pending transfer under an objection, an ambient unit and an identity mismatch.
use super::triage::{events, follow_rows, time, wide_history};
use super::*;

const GOLDEN: &str = "case_board.golden.json";

fn at(hour: i64) -> String {
    (time(hour).as_micros() / 1_000_000).to_string()
}

fn board(envelope: &Envelope) -> &JsonObject {
    obj(envelope.data(), "board")
}

fn cases(envelope: &Envelope) -> Vec<&str> {
    arr(board(envelope), "cases")
        .iter()
        .map(|row| text(item(row), "case"))
        .collect()
}

fn case<'a>(envelope: &'a Envelope, id: &str) -> &'a JsonObject {
    arr(board(envelope), "cases")
        .iter()
        .map(item)
        .find(|row| text(row, "case") == id)
        .unwrap_or_else(|| panic!("{id} is not on the board"))
}

#[test]
fn the_board_puts_the_first_clock_to_run_out_on_top_and_agrees_with_case_show() {
    let world = provision_events(&events());
    let before = partition_bytes(&world.dir.join("ledger"));
    let (raw, all) = call_at(&world, &at(35), &["case", "board"], 0);
    // C-1-4 must be countersigned by hour 39, C-1-3 is held ambient until hour 42, and neither of
    // the other two has a clock.
    assert_eq!(cases(&all), ["C-1-4", "C-1-3", "C-1-1", "C-1-2"]);
    assert_eq!(text(board(&all), "open_cases"), "4");
    assert_eq!(text(board(&all), "past_due_clocks"), "0");
    for (id, state, clock) in [
        ("C-1-4", "InTransfer", Some("CustodyCountersignature")),
        ("C-1-3", "InCustody", Some("HoldingClock")),
        ("C-1-1", "CustodyUnknown", None),
        ("C-1-2", "InCustody", None),
    ] {
        let row = case(&all, id);
        assert_eq!(text(obj(row, "custody"), state), "1", "{id}");
        let next = row.get("next_clock").and_then(JsonValue::as_object);
        assert_eq!(next.map(|next| text(next, "kind")), clock, "{id}");
        // The case's own page raises the same holds and runs the same clocks.
        let (_, one) = call_at(&world, &at(35), &["case", "show", id], 0);
        assert_eq!(
            text(row, "interlock_count"),
            one.holds().len().to_string(),
            "{id}"
        );
        assert_eq!(
            text(row, "running_clocks"),
            one.deadlines().len().to_string(),
            "{id}"
        );
        let named: Vec<_> = arr(row, "interlocks")
            .iter()
            .map(|hold| text(item(hold), "id"))
            .collect();
        assert_eq!(named.len(), one.holds().len().min(2), "{id}");
        assert!(
            named
                .iter()
                .all(|id| one.holds().iter().any(|hold| hold.id == *id)),
            "{id}"
        );
    }
    assert_eq!(all.next_actions()[0].command.verb, "case show");
    assert_eq!(all.next_actions()[0].command.argv, ["C-1-4"]);

    let (_, clocks) = call_at(&world, &at(35), &["case", "board", "--focus", "clocks"], 0);
    assert_eq!(cases(&clocks), ["C-1-4", "C-1-3"]);
    let (_, held) = call_at(&world, &at(35), &["case", "board", "--focus", "custody"], 0);
    assert_eq!(cases(&held), ["C-1-4", "C-1-1", "C-1-2"]);
    // A filter chooses rows and changes nothing in them.
    for (kept, id) in [(&clocks, "C-1-3"), (&held, "C-1-2")] {
        assert_eq!(case(kept, id), case(&all, id));
        assert_eq!(text(board(kept), "open_cases"), "4");
    }
    let (_, site) = call_at(&world, &at(35), &["case", "board", "--site", "S-10"], 0);
    assert_eq!(cases(&site), cases(&all));

    // Both clocks have run out by hour 43, and the rows and the total say so.
    let (_, late) = call_at(&world, &at(43), &["case", "board"], 0);
    assert_eq!(text(board(&late), "past_due_clocks"), "2");
    for id in ["C-1-4", "C-1-3"] {
        let next = obj(case(&late, id), "next_clock");
        assert_eq!(next.get("past_due"), Some(&JsonValue::Bool(true)), "{id}");
    }

    let plain = read_command(&world, &at(43))
        .args(["case", "board"])
        .output()
        .unwrap();
    assert!(plain.status.success());
    let plain = String::from_utf8(plain.stdout).unwrap();
    assert!(plain.starts_with("4 of 4 open cases at "), "{plain}");
    let first = plain.lines().nth(1).unwrap();
    assert!(
        first.starts_with("C-1-4  S-10") && first.contains("past due"),
        "{plain}"
    );

    assert!(partition_bytes(&world.dir.join("ledger")) == before);
    let filed = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/goldens/envelopes")
        .join(GOLDEN);
    assert_goldens(&[(GOLDEN, &raw, &fs::read(filed).unwrap_or_default())]);
}

#[test]
fn a_long_board_pages_every_case_once_and_restarts_when_a_clock_runs_out() {
    let world = provision_events(&wide_history());
    let (_, first) = call_at(&world, &at(2), &["case", "board"], 0);
    let mut page = first.clone();
    let mut seen = Vec::new();
    loop {
        assert_eq!(text(board(&page), "open_cases"), "65");
        let rows = cases(&page);
        assert!(!rows.is_empty());
        seen.extend(rows.into_iter().map(str::to_owned));
        assert!(seen.len() <= 65);
        let list = page.page().unwrap().list.as_ref().unwrap();
        if list.next_cursor.is_none() {
            break;
        }
        page = follow_rows(&world, &at(2), &page, 0);
    }
    // Only C-9-65 has units, all ambient, so its clocks put it first. The rest follow by id.
    let want: Vec<_> = std::iter::once(65)
        .chain(1..=64)
        .map(|n| format!("C-9-{n}"))
        .collect();
    assert_eq!(seen, want);

    // The holding clocks started at hour 1. A later page an hour on still continues. One after they
    // ran out would mix rows from before the limit with rows from after it, so it refuses.
    follow_rows(&world, &at(3), &first, 0);
    let stale = follow_rows(&world, &at(200), &first, 2);
    assert_eq!(refusal(&stale, 346).0, "case board");
}

#[test]
fn a_bad_selection_refuses_with_a_command_that_runs() {
    let world = provision_events(&events());
    for (args, argv, nearest) in [
        (
            vec!["--focus", "clock"],
            vec!["--focus", "clocks"],
            "clocks",
        ),
        (
            vec!["--site", "S-10", "--focus", "custodian"],
            vec!["--site", "S-10", "--focus", "custody"],
            "custody",
        ),
        (vec!["--site", "S-11"], vec!["--site", "S-10"], "S-10"),
        (
            vec!["--site", "S-11", "--focus", "packets"],
            vec!["--site", "S-10"],
            "S-10",
        ),
    ] {
        let mut command = vec!["case", "board"];
        command.extend(&args);
        let (_, refused) = call_at(&world, &at(35), &command, 2);
        let (verb, fix, near) = refusal(&refused, 346);
        assert_eq!(
            (verb.as_str(), near.as_deref()),
            ("case board", Some(nearest)),
            "{args:?}"
        );
        assert_eq!(fix, argv, "{args:?}");
        let mut fixed = vec!["case", "board"];
        fixed.extend(&argv);
        call_at(&world, &at(35), &fixed, 0);
    }
    // Packets come at M1, and an argument or an empty --focus is a usage error.
    for args in [
        vec!["case", "board", "--focus", "packets"],
        vec!["case", "board", "C-1-1"],
        vec!["case", "board", "--focus"],
    ] {
        let (_, refused) = call_at(&world, &at(35), &args, 2);
        refusal(&refused, 346);
    }
}
