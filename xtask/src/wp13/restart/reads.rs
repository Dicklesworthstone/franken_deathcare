//! Operator-visible evidence from the admitted CLI. No fixture writes and no
//! raw case payload, key, trace or command output in the test report.
use super::history::MARKER;
use super::inputs::{BASE, at};
use super::*;
use crate::m0_reads_custody::{invoke_at, partition_digest};
use fdcare_claim::envelope::{
    AnchorFreshness, DeadlineState, Envelope, JsonObject, JsonValue as Field, VerifyOptions,
    format_dc_instant_rfc3339 as instant,
};

fn string<'a>(o: &'a JsonObject, name: &str) -> ResultOf<&'a str> {
    o.get(name)
        .and_then(Field::as_str)
        .ok_or_else(|| format!("missing string {name}").into())
}

fn object<'a>(o: &'a JsonObject, name: &str) -> ResultOf<&'a JsonObject> {
    o.get(name)
        .and_then(Field::as_object)
        .ok_or_else(|| format!("missing object {name}").into())
}

fn array<'a>(o: &'a JsonObject, name: &str) -> ResultOf<&'a [Field]> {
    o.get(name)
        .and_then(Field::as_array)
        .ok_or_else(|| format!("missing list {name}").into())
}

fn only<'a>(o: &'a JsonObject, name: &str) -> ResultOf<&'a JsonObject> {
    let [Field::Object(row)] = array(o, name)? else {
        return Err(format!("expected exactly one row for {name}").into());
    };
    Ok(row)
}

fn check_private(raw: &str, state: &WorldRegisterProjection) -> ResultOf<()> {
    let leaks = |key: Digest32| raw.contains(&key.to_hex());
    if raw.contains(MARKER)
        || [
            "decedent_key",
            "party_key",
            "tag_digest",
            "act_ref",
            "trustee_role",
            "price_list_digest",
        ]
        .iter()
        .any(|name| raw.contains(&format!("\"{name}\"")))
        || state
            .units
            .values()
            .any(|u| leaks(u.decedent.as_digest()) || leaks(u.tag.as_digest()))
        || state
            .contracts
            .values()
            .any(|c| leaks(c.purchaser.as_digest()) || leaks(c.beneficiary.as_digest()))
        || (0x61..=0x66).any(|byte| leaks(Digest32::from_bytes([byte; 32])))
    {
        return Err("operator read disclosed a private register value".into());
    }
    Ok(())
}

struct Reader<'a> {
    dir: &'a Path,
    binary: &'a Path,
    anchor: &'a Anchor,
    state: &'a WorldRegisterProjection,
    hour: i64,
}

impl Reader<'_> {
    fn read(&self, argv: &[&str], exit: i32) -> ResultOf<Envelope> {
        let verb = match argv {
            [group @ ("case" | "ops" | "cert" | "ledger"), action, ..] => {
                format!("{group} {action}")
            }
            [command @ ("triage" | "next" | "replay"), ..] => (*command).to_owned(),
            _ => return Err("unlisted register read".into()),
        };
        let args = argv.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let epoch = (BASE + self.hour * 3600).to_string();
        let invoke = || invoke_at(self.dir, self.binary, &args, &epoch);
        let first = invoke()?;
        if first.0 != exit || first != invoke()? {
            return Err(
                format!("{verb} was not repeatable at exit {exit} (saw {})", first.0).into(),
            );
        }
        check_private(&first.1, self.state)?;
        check_private(&first.2, self.state)?;
        let envelope = Envelope::decode_and_verify(
            first.1.trim(),
            &VerifyOptions {
                require_certificate: true,
                ..VerifyOptions::default()
            },
        )?;
        if envelope.verb() != verb
            || i32::from(envelope.exit()) != exit
            || envelope
                .world()
                .is_none_or(|w| w.kind != WorldKind::Sim || w.instance != "W-custody")
        {
            return Err(format!("wrong verb, world or exit on {verb}").into());
        }
        // Orientation and refusals seal their registry anchor. The six
        // concrete register heads for triage live in its custody snapshot.
        if exit == 0 {
            let cut = envelope.anchor();
            if cut.freshness != AnchorFreshness::Current
                || cut.heads.len() != self.anchor.0.len()
                || !self.anchor.0.iter().all(|(cell, seq, d)| {
                    cut.heads.iter().any(|h| {
                        h.cell == cell.canonical_id() && h.seq == *seq && h.digest == d.to_hex()
                    })
                })
            {
                return Err(format!("wrong committed heads on {verb}").into());
            }
        }
        Ok(envelope)
    }

    fn ledger(&self, cut: usize) -> ResultOf<usize> {
        let head = self.read(&["ledger", "head"], 0)?;
        let verified = self.read(&["ledger", "verify"], 0)?;
        let names = array(head.data(), "cells")?;
        let cells = array(verified.data(), "cells")?;
        let empty = array(verified.data(), "empty_cells")?;
        // Both reads enumerate every provisioned cell, including Contract
        // before the sale. An empty cell contributes no head to the anchor.
        let expected_empty = if cut == 1 {
            vec![Field::Str(CellId::Contract.canonical_id().to_owned())]
        } else {
            Vec::new()
        };
        if string(head.data(), "anchor_ref")? != self.anchor.to_anchor_ref()?.to_string()
            || verified.data().get("verified") != Some(&Field::Bool(true))
            || names.len() != FIVE_REGISTER_CELLS.len() + 1
            || cells.len() != names.len()
            || cells.len() != self.anchor.0.len() + empty.len()
            || empty != expected_empty
            || array(head.data(), "empty_cells")? != empty
        {
            return Err("provisioned cells, empty cells or verified heads disagree".into());
        }
        for cell in std::iter::once(CellId::OperationJournal).chain(FIVE_REGISTER_CELLS) {
            if !names
                .iter()
                .any(|name| name.as_str() == Some(cell.canonical_id()))
            {
                return Err(format!("ledger head omitted {cell}").into());
            }
            let row = cells
                .iter()
                .filter_map(Field::as_object)
                .find(|r| r.get("cell").and_then(Field::as_str) == Some(cell.canonical_id()))
                .ok_or("verified cell missing")?;
            let matches_head = match self.anchor.hwm(cell) {
                Some((seq, digest)) => {
                    string(row, "head_seq")? == seq.to_string()
                        && string(row, "head_digest")? == digest.to_hex()
                        && string(row, "record_count")? == (seq + 1).to_string()
                }
                None => {
                    cut == 1
                        && cell == CellId::Contract
                        && row.get("head_seq") == Some(&Field::Null)
                        && row.get("head_digest") == Some(&Field::Null)
                        && string(row, "record_count")? == "0"
                }
            };
            if !matches_head || string(row, "uncommitted_tail_bytes")? != "0" {
                return Err(
                    format!("ledger verification count or digest disagrees for {cell}").into(),
                );
            }
        }
        Ok(empty.len())
    }

    fn snapshot(&self, cut: usize) -> ResultOf<usize> {
        let ops = self.read(&["ops", "snapshot"], 0)?;
        let snap = object(ops.data(), "snapshot")?;
        let counts = object(snap, "counts")?;
        let site = only(snap, "sites")?;
        let clocks = object(snap, "clocks")?;
        let running = match cut {
            1 => &["C-1-1", "C-1-3"][..],
            2 => &["C-1-3"][..],
            _ => &[],
        };
        let mut subjects = Vec::new();
        for deadline in ops.deadlines() {
            if deadline.kind != "HoldingClock"
                || deadline.state != DeadlineState::Estimated
                || deadline.due != at(24)
            {
                return Err("wrong ambient deadline".into());
            }
            subjects.push(deadline.subject.as_str());
        }
        subjects.sort_unstable();
        let occupancy = if cut == 3 { "2" } else { "1" };
        if subjects != running
            || string(clocks, "running")? != running.len().to_string()
            || string(snap, "anchor_ref")? != self.anchor.to_anchor_ref()?.to_string()
            || string(snap, "state_digest")? != self.state.state_digest().to_hex()
            || string(counts, "cases")? != "3"
            || string(counts, "units")? != "3"
            || string(counts, "open_discrepancies")? != "0"
            || string(counts, "refrigerated")? != occupancy
            || string(site, "site")? != "S-10"
            || string(site, "rated_bays")? != "4"
            || string(site, "refrigerated_occupancy")? != occupancy
            || site.get("at_capacity") != Some(&Field::Bool(false))
        {
            return Err("operator snapshot lost a unit, deadline or committed state".into());
        }
        for kind in RegisterCellKind::ALL_FIVE {
            if string(object(snap, "registers")?, kind.slug())?
                != self.state.cell_state_digest(kind).to_hex()
            {
                return Err(format!("operator summary stale for {}", kind.canonical_id()).into());
            }
        }
        if cut == 3 {
            check_hold(&ops)?;
            if string(clocks, "unresolved_holding_breaches")? != "1"
                || string(clocks, "custody_digest_v3")?
                    != self
                        .state
                        .cell_state_digest_v3(RegisterCellKind::Custody)
                        .to_hex()
            {
                return Err("missing evidence of the late physical recovery".into());
            }
        } else if !ops.holds().is_empty() || clocks.get("unresolved_holding_breaches").is_some() {
            return Err("a refusal created a physical breach".into());
        }
        Ok(subjects.len())
    }

    fn cases(&self, cut: usize, evidence: &mut Evidence) -> ResultOf<()> {
        for (n, id) in [(1, "C-1-1"), (2, "C-1-2"), (3, "C-1-3")] {
            let case = self.read(&["case", "show", id], 0)?;
            let row = object(case.data(), "case")?;
            let unit = only(object(case.data(), "custody")?, "units")?;
            let buried = n == 1 && cut >= 2;
            let late = n == 3 && cut == 3;
            if string(row, "case")? != id
                || string(unit, "unit")? != format!("U-10{n}")
                || string(row, "status")?
                    != if buried {
                        "DispositionScheduled"
                    } else {
                        "Open"
                    }
                || string(unit, "state")? != if buried { "Interred" } else { "InCustody" }
                || unit.get("stage2_identity_act_recorded") != Some(&Field::Bool(buried))
                || unit.get("holding_breach").is_some() != late
                || (!late && !case.holds().is_empty())
            {
                return Err(format!("operator case or unit state changed for {id}").into());
            }
            if buried {
                if unit.get("bay") != Some(&Field::Null)
                    || unit.get("holder") != Some(&Field::Null)
                    || !case.deadlines().is_empty()
                {
                    return Err("interred unit still holds a bay or clock".into());
                }
                continue;
            }
            let cold = n == 2 || late;
            if string(unit, "bay")? != format!("B-{}", if late { 4 } else { n })
                || string(unit, "environment")? != if cold { "Refrigerated" } else { "Ambient" }
                || string(unit, "holder")? != if n == 1 { "director" } else { "intake" }
                || (cold
                    && (!case.deadlines().is_empty()
                        || unit.get("holding_clock") != Some(&Field::Null)))
                || (!cold
                    && !matches!(case.deadlines(),[d] if d.subject==id && d.due==at(24) && d.kind=="HoldingClock"))
            {
                return Err(format!("operator cannot locate unit for {id}").into());
            }
            if late {
                check_hold(&case)?;
                let b = object(unit, "holding_breach")?;
                if string(b, "since")? != instant(at(0))
                    || string(b, "due")? != instant(at(24))
                    || string(b, "observed_at")? != instant(at(25))
                    || string(b, "refusal")? != "FDCARE-REF-122"
                    || string(b, "basis")? != "provisional_sim_ambient"
                    || b.get("blocking") != Some(&Field::Bool(true))
                {
                    return Err("wrong evidence for the missed deadline".into());
                }
                let code = string(b, "refusal")?
                    .strip_prefix("FDCARE-REF-")
                    .ok_or("missing holding refusal")?
                    .parse::<u16>()?;
                evidence.insert("holding_refusal".into(), JsonValue::Int(code.into()));
            }
        }
        Ok(())
    }

    fn orientation(&self, evidence: &mut Evidence) -> ResultOf<()> {
        let board = self.read(&["case", "board", "--focus", "custody"], 0)?;
        let row = only(object(board.data(), "board")?, "cases")?;
        let triage = self.read(&["triage", "--focus", "custody"], 4)?;
        let next = self.read(&["next", "--count", "1"], 4)?;
        let snapshot = object(object(triage.data(), "context")?, "custody_snapshot")?;
        let heads = array(snapshot, "heads")?;
        if heads.len() != self.anchor.0.len()
            || !self.anchor.0.iter().all(|(cell, seq, digest)| {
                heads.iter().filter_map(Field::as_object).any(|h| {
                    h.get("cell").and_then(Field::as_str) == Some(cell.canonical_id())
                        && h.get("seq").and_then(Field::as_str) == Some(seq.to_string().as_str())
                        && h.get("digest").and_then(Field::as_str) == Some(digest.to_hex().as_str())
                })
            })
        {
            return Err("triage has a stale custody snapshot".into());
        }
        let tier = array(triage.data(), "next_actions")?
            .first()
            .and_then(Field::as_object)
            .ok_or("no custody tier")?;
        let alert = only(tier, "items")?;
        let source = array(tier, "sources")?
            .iter()
            .filter_map(Field::as_object)
            .find(|r| r.get("id").and_then(Field::as_str) == Some("clock_breaches"))
            .ok_or("missing clock source")?;
        if string(row, "case")? != "C-1-3"
            || row.get("next_clock") != Some(&Field::Null)
            || string(source, "state")? != "live"
            || string(source, "items_count")? != "1"
            || string(alert, "id")? != "holding-breach-U-103"
            || alert.get("time_left_s") != Some(&Field::Null)
            || string(object(next.data(), "next")?, "reserved_acts_proposed")? != "0"
        {
            return Err("operator cannot distinguish the unresolved breach".into());
        }
        let mut followed = 0;
        for view in [&triage, &next] {
            let code = self.follow_case(view)?;
            evidence.insert("changed_cursor".into(), JsonValue::Int(code.into()));
            followed += 1;
        }
        evidence.insert("case_links".into(), JsonValue::Int(followed));
        evidence.insert("unresolved".into(), JsonValue::str(string(row, "case")?));
        Ok(())
    }

    fn follow_case(&self, view: &Envelope) -> ResultOf<u16> {
        let mut links = view
            .next_actions()
            .iter()
            .filter(|a| a.command.verb == "case show");
        let link = &links.next().ok_or("no case action")?.command;
        if link.program != "fdcare" || links.next().is_some() {
            return Err("orientation did not resolve one affected case".into());
        }
        let args = link.argv.iter().map(String::as_str).collect::<Vec<_>>();
        let [
            "C-1-3",
            "--world",
            WORLD,
            "--json",
            "--limit",
            limit,
            "--cursor",
            cursor,
        ] = args.as_slice()
        else {
            return Err("the offered action lost its world or page selection".into());
        };
        let limit = limit.parse::<u32>()?;
        let prefix = cursor
            .strip_suffix(":0")
            .filter(|s| s.starts_with("cu1:"))
            .ok_or("the affected unit must be on the first case page")?;
        let mut command = vec!["case", "show"];
        command.extend_from_slice(&args);
        let shown = self.read(&command, 0)?;
        check_hold(&shown)?;
        let page = shown
            .page()
            .and_then(|p| p.list.as_ref())
            .ok_or("case action returned no page")?;
        let unit = only(object(shown.data(), "custody")?, "units")?;
        if page.cursor.as_deref() != Some(*cursor)
            || page.limit != limit
            || page.truncated
            || string(object(shown.data(), "case")?, "case")? != "C-1-3"
            || string(unit, "unit")? != "U-103"
            || string(object(unit, "holding_breach")?, "due")? != instant(at(24))
        {
            return Err("the offered page hid the unresolved obligation".into());
        }
        let stale = format!("{prefix}:1");
        *command.last_mut().ok_or("missing cursor")? = &stale;
        let rejected = self.read(&command, 2)?;
        let code = rejected
            .refusal()
            .ok_or("missing cursor refusal")?
            .code
            .as_u16();
        if code != 346 || rejected.data().get("custody").is_some() {
            return Err("a changed case cursor still read a unit".into());
        }
        Ok(code)
    }

    fn replay(&self, report: &JsonValue) -> ResultOf<u64> {
        let digest = json_str(report, "certificate").ok_or("no certificate")?;
        let output = json_str(report, "output").ok_or("no replay output")?;
        let cert = self.read(&["cert", "show", digest], 0)?;
        let replay = self.read(&["replay", digest], 0)?;
        for env in [&cert, &replay] {
            if string(env.data(), "class")? != "Exact"
                || string(env.data(), "certificate")? != digest
                || string(env.data(), "output")? != output
            {
                return Err("certificate or exact replay binding changed".into());
            }
        }
        let records = string(replay.data(), "replayed_records")?;
        let replayed = records.parse::<u64>()?;
        if string(cert.data(), "code_rev")? != format!("sim-source-{}", inputs::revision())
            || string(cert.data(), "seed_plan")? != "register-restart-185"
            || string(replay.data(), "result")? != "match"
            || records != "32"
            || json_u64(report, "records") != Some(replayed)
            || string(replay.data(), "anchor_ref")? != self.anchor.to_anchor_ref()?.to_string()
            || replay.data().get("anchor_is_current") != Some(&Field::Bool(true))
        {
            return Err("replay did not cover the entire current Sim cut".into());
        }
        Ok(replayed)
    }
}

fn check_hold(env: &Envelope) -> ResultOf<()> {
    if !matches!(env.holds(),[h] if h.id=="HOLDING-U-103" && h.predicate=="clock_breach"
        && h.clears_on=="no Sim clearance available")
    {
        return Err("missing or clearable holding breach".into());
    }
    Ok(())
}

pub(super) fn check(
    dir: &Path,
    binary: &Path,
    anchor: &Anchor,
    state: &WorldRegisterProjection,
    cut: usize,
    cert: Option<&JsonValue>,
) -> ResultOf<Evidence> {
    let before = partition_digest(dir)?;
    let reader = Reader {
        dir,
        binary,
        anchor,
        state,
        hour: if cut == 3 { 26 } else { 9 },
    };
    let mut evidence = Evidence::new();
    let empty = reader.ledger(cut)?;
    evidence.insert("empty_cells".into(), JsonValue::Int(empty.try_into()?));
    let count = reader.snapshot(cut)?;
    evidence.insert("deadlines".into(), JsonValue::Int(count.try_into()?));
    reader.cases(cut, &mut evidence)?;
    if cut == 3 {
        reader.orientation(&mut evidence)?;
        let replayed = reader.replay(cert.ok_or("missing replay binding")?)?;
        evidence.insert("replayed".into(), JsonValue::Int(replayed.into()));
    }
    if before != partition_digest(dir)? {
        return Err("an operator read wrote to the partition".into());
    }
    Ok(evidence)
}

pub(super) fn interrupted(
    dir: &Path,
    binary: &Path,
    anchor: &Anchor,
    state: &WorldRegisterProjection,
) -> ResultOf<u16> {
    let before = partition_digest(dir)?;
    let reader = Reader {
        dir,
        binary,
        anchor,
        state,
        hour: 9,
    };
    let mut observed = None;
    for argv in [&["ops", "snapshot"][..], &["case", "show", "C-1-1"][..]] {
        let refused = reader.read(argv, 3)?;
        let code = refused
            .refusal()
            .ok_or("missing interrupted read refusal")?
            .code
            .as_u16();
        if code != 121
            || refused.data().get("snapshot").is_some()
            || refused.data().get("custody").is_some()
        {
            return Err("served a partially published register operation".into());
        }
        observed = Some(code);
    }
    if before != partition_digest(dir)? {
        return Err("interrupted read repaired the store".into());
    }
    observed.ok_or_else(|| "no interrupted read".into())
}
