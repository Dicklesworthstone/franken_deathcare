//! §10.8. Reviewed historical coverage is deliberately positive, never the
//! complement of clauses_open. The main record mentions (f) but does not earn it.
use super::*;
use fdcare_core::time::{DcInstant, Interval};
use fdcare_ledger::witness::is_witness_strictly_before_cutoff;

const BASE: &str = "97ef5313387a3d5cd78b7ae12a3bf2843a06e618790eef33c343c57ef579cf44";
const FAULTS: &str = "ee6b6d20fce800a6b39d1ccce1d071134b73044f7f2a2d8ef055da9cc8c0a243";
const CLAUSES: [&str; 7] = ["a", "b", "c", "d", "e", "f", "g"];
type Row = BTreeMap<String, TomlValue>;

fn instant(r: &Row, k: &str) -> Option<DcInstant> {
    Some(DcInstant::from_micros(
        i64::try_from(r.get(k)?.as_i128()?).ok()?,
    ))
}

fn digest<'a>(r: &'a Row, k: &str) -> Option<&'a str> {
    str_of(r, k).filter(|s| is_hex64(s) && s.bytes().any(|c| c != b'0'))
}

// A producer attests receipt verification. Offline reconstruction additionally
// checks interval order, rejects equality and requires a non-Sim identity.
// This is not a substitute for verifying the witness against the live ledger.
fn before(r: &Row) -> bool {
    let (Some(lo), Some(hi), Some(reg), Some(cut)) = (
        instant(r, "accepted_lo_us"),
        instant(r, "accepted_hi_us"),
        instant(r, "registered_us"),
        instant(r, "cutoff_lower_us"),
    ) else {
        return false;
    };
    reg <= hi
        && str_of(r, "witness") == Some("GitAnchor")
        && r.get("verified").and_then(TomlValue::as_bool) == Some(true)
        && is_witness_strictly_before_cutoff(Interval::new(lo, hi).ok(), Some(cut))
}

fn month(s: &str) -> bool {
    let Some((year, n)) = s.split_once('-') else {
        return false;
    };
    year.len() == 4
        && year.bytes().all(|b| b.is_ascii_digit())
        && n.len() == 2
        && n.bytes().all(|b| b.is_ascii_digit())
        && matches!(n.parse::<u8>(), Ok(1..=12))
}

fn monthly(doc: &TomlDocument) -> bool {
    let Ok(rows) = tables(doc, "wonder_batch") else {
        return false;
    };
    let mut months = BTreeSet::new();
    let mut batches = BTreeSet::new();
    let mut witnesses = BTreeSet::new();
    rows.len() >= 3
        && rows.into_iter().all(|r| {
            str_of(r, "unit") == Some("WONDER-county-month")
                && before(r)
                && str_of(r, "month").is_some_and(|m| month(m) && months.insert(m))
                && digest(r, "batch").is_some_and(|d| batches.insert(d))
                && digest(r, "receipt").is_some_and(|d| witnesses.insert(d))
        })
}

fn registration(doc: &TomlDocument) -> bool {
    let Ok(rows) = tables(doc, "sci_registration") else {
        return false;
    };
    !rows.is_empty()
        && rows.into_iter().all(|r| {
            str_of(r, "unit") == Some("SCI-KPI-vector")
                && before(r)
                && r.get("unpublished_at_registration")
                    .and_then(TomlValue::as_bool)
                    == Some(true)
                && digest(r, "vector").is_some()
                && digest(r, "receipt").is_some()
                && str_of(r, "next_quarter").is_some_and(|q| !q.trim().is_empty())
        })
}

fn descriptive(doc: &TomlDocument) -> bool {
    let Ok(rows) = tables(doc, "tape_fixture") else {
        return false;
    };
    let mut names = BTreeSet::new();
    let mut results = BTreeSet::new();
    rows.len() == 4
        && rows.into_iter().all(|r| {
            let Some(name) = str_of(r, "case") else {
                return false;
            };
            let code = match name {
                "delayed-pull" | "early-release" | "overlapping-interval" => 225,
                "tampered-token" => 239,
                _ => return false,
            };
            names.insert(name)
                && str_of(r, "outcome") == Some("Descriptive")
                && r.get("refusal").and_then(TomlValue::as_usize) == Some(code)
                && digest(r, "result").is_some_and(|d| results.insert(d))
        })
}

pub(super) fn gaps(records: &[&RecordFile]) -> Vec<String> {
    let mut earned = BTreeSet::new();
    let mut issues = Vec::new();
    let mut inputs = Vec::new();
    let mut decisions = Vec::new();
    for r in records {
        if r.doc.get("tape_decision").is_some() {
            decisions.push(*r);
            continue;
        }
        inputs.push(r.digest.as_str());
        match r.digest.as_str() {
            BASE if r.problems.is_empty() => earned.extend(["a", "d", "e"]),
            FAULTS if r.problems.is_empty() => {
                earned.insert("f");
            }
            _ => issues.push(format!(
                "GATE-TAPE-01: {} unrecognized or conflicting component",
                r.rel
            )),
        }
    }
    if let [decision] = decisions.as_slice() {
        let bound = decision
            .doc
            .get("tape_decision")
            .and_then(TomlValue::as_table)
            .is_some_and(|t| {
                str_of(t, "scope") == Some("M0/10.8")
                    && str_array(t, "tape_decision", "supersedes")
                        .is_ok_and(|links| links == inputs)
                    && inputs.len() == 2
                    && inputs.contains(&BASE)
                    && inputs.contains(&FAULTS)
                    && str_of(t, "payload").is_some_and(|s| s == decision_digest(&decision.doc))
            });
        if !bound || !decision.problems.is_empty() {
            issues.push(
                "GATE-TAPE-01: invalid decision scope, payload or ordered component digests".into(),
            );
        } else {
            for (key, ok) in [
                ("b", monthly(&decision.doc)),
                ("c", registration(&decision.doc)),
                ("g", descriptive(&decision.doc)),
            ] {
                if ok {
                    earned.insert(key);
                }
            }
            for key in &decision.clauses_open {
                earned.remove(key.as_str());
            }
        }
    } else if !decisions.is_empty() {
        issues.push("GATE-TAPE-01: conflicting authoritative decisions".into());
    }
    let missing: Vec<_> = CLAUSES
        .into_iter()
        .filter(|key| !earned.contains(*key))
        .collect();
    if !missing.is_empty() {
        issues.push(format!(
            "GATE-TAPE-01: unproved clauses {}",
            missing.join(", ")
        ));
    }
    issues
}

fn decision_digest(doc: &TomlDocument) -> String {
    let mut payload = doc.clone();
    if let Some(TomlValue::Table(t)) = payload.root.get_mut("tape_decision") {
        t.remove("payload");
    }
    canonical_digest(&payload).to_hex()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn historical() -> Vec<RecordFile> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut errors = Vec::new();
        let cases = list_m0_records(root, &mut errors)
            .into_iter()
            .filter(|r| r.id == "GATE-TAPE-01" && [BASE, FAULTS].contains(&r.digest.as_str()))
            .collect::<Vec<_>>();
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(cases.len(), 2);
        cases
    }

    fn fixture() -> String {
        let mut raw = format!(
            r#"[gate]
id = "GATE-TAPE-01"
milestone = "M0"
version = 1
bead = "test-only"
owner = "§10.8"
command = "cargo test -p xtask --lib evidence::tape"
log_path = "target/test-logs/test-only.jsonl"
effect = "Blocks"
outcome = "Passed"
arithmetic = "3 monthly batches, 1 SCI registration, 4 descriptive fixtures"

[tape_decision]
scope = "M0/10.8"
supersedes = ["{FAULTS}", "{BASE}"]
payload = "unsealed"
"#
        );
        for i in 1..=3 {
            let _ = writeln!(
                raw,
                r#"
[[wonder_batch]]
unit = "WONDER-county-month"
month = "2026-0{i}"
batch = "{}"
receipt = "{}"
witness = "GitAnchor"
verified = true
registered_us = 11
accepted_lo_us = 12
accepted_hi_us = 13
cutoff_lower_us = 14"#,
                b3(&[i]),
                b3(&[i + 3])
            );
        }
        let _ = writeln!(
            raw,
            r#"
[[sci_registration]]
unit = "SCI-KPI-vector"
vector = "{}"
receipt = "{}"
next_quarter = "2026Q4"
unpublished_at_registration = true
witness = "GitAnchor"
verified = true
registered_us = 21
accepted_lo_us = 22
accepted_hi_us = 23
cutoff_lower_us = 24"#,
            b3(b"vector"),
            b3(b"sci")
        );
        for (case, code) in [
            ("early-release", 225),
            ("delayed-pull", 225),
            ("overlapping-interval", 225),
            ("tampered-token", 239),
        ] {
            let _ = writeln!(
                raw,
                r#"
[[tape_fixture]]
case = "{case}"
outcome = "Descriptive"
refusal = {code}
result = "{}""#,
                b3(case.as_bytes())
            );
        }
        raw
    }

    fn sealed_fixture(raw: &str) -> String {
        raw.replace("unsealed", &decision_digest(&parse_toml(raw).unwrap()))
    }

    #[test]
    fn tape_requires_positive_ordered_complete_evidence() {
        let records = historical();
        let historical: Vec<_> = records.iter().collect();
        assert_eq!(
            gaps(&historical),
            ["GATE-TAPE-01: unproved clauses b, c, g"]
        );
        let raw = fixture();
        let assess = |body: &str, duplicate: bool| {
            let text = sealed_fixture(body);
            let decision =
                records::parse("gate_records/test.toml", &text, parse_toml(&text).unwrap())
                    .unwrap()
                    .unwrap();
            let mut all = historical.clone();
            all.push(&decision);
            if duplicate {
                all.push(&decision);
            }
            gaps(&all)
        };
        assert!(assess(&raw, false).is_empty());
        assert!(!assess(&raw, true).is_empty());
        for (from, to, expected) in [
            ("accepted_hi_us = 13", "accepted_hi_us = 14", "b"),
            ("2026-02", "2026-01", "b"),
            ("verified = true", "verified = false", "b"),
            ("GitAnchor", "SimWitness", "b"),
            ("accepted_lo_us = 12", "accepted_lo_us = 15", "b"),
            (
                "unpublished_at_registration = true",
                "unpublished_at_registration = false",
                "c",
            ),
            ("registered_us = 21", "registered_us = 24", "c"),
            ("accepted_hi_us = 23", "accepted_hi_us = 24", "c"),
            ("Descriptive", "Eligible", "g"),
            ("refusal = 239", "refusal = 225", "g"),
            ("tampered-token", "delayed-pull", "g"),
        ] {
            let changed = raw.replacen(from, to, 1);
            assert_ne!(changed, raw);
            assert_eq!(
                assess(&changed, false),
                [format!("GATE-TAPE-01: unproved clauses {expected}")],
                "{from}"
            );
        }
        let start = raw.find("[[wonder_batch]]").unwrap();
        let end = start + 1 + raw[start + 1..].find("[[wonder_batch]]").unwrap();
        let dropped = format!("{}{}", &raw[..start], &raw[end..]);
        assert_eq!(
            assess(&dropped, false),
            ["GATE-TAPE-01: unproved clauses b"]
        );
        for changed in [
            raw.replace("M0/10.8", "M1/10.8"),
            raw.replace(
                &format!("\"{FAULTS}\", \"{BASE}\""),
                &format!("\"{BASE}\", \"{FAULTS}\""),
            ),
            raw.replace(&format!("\"{FAULTS}\", "), ""),
            raw.replace("Passed", "FailedMachinery"),
        ] {
            assert_ne!(raw, changed);
            assert!(!assess(&changed, false).is_empty());
        }
    }

    #[test]
    fn aggregate_survives_real_bundle_rebuild_only_with_matching_components() {
        let root = super::super::tests::scratch("tape-aggregate");
        let path = root.join("gate_records/GATE-TAPE-01-aggregate.toml");
        for (input, proved) in [
            (fixture(), true),
            (
                fixture().replacen("accepted_hi_us = 13", "accepted_hi_us = 14", 1),
                false,
            ),
        ] {
            fs::write(&path, sealed_fixture(&input)).unwrap();
            let bundle = build(&root).unwrap();
            let tape_open = bundle.claims[0]
                .missing
                .iter()
                .any(|s| s.contains("GATE-TAPE-01"));
            assert_eq!(tape_open, !proved);
            assert!(
                verify_text(&root, BUNDLE_PATH, &render(&bundle))
                    .violations
                    .is_empty()
            );
        }
    }
}
