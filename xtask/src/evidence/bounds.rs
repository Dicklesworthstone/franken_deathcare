//! One-sided 95% upper bounds for zero events, §34.3. The arithmetic
//! describes only the registered sampling population, never the user or
//! an individual case. Deterministic battery results remain exact counts.
use super::*;
use std::cmp::Ordering;

const SCALE: u128 = 1_000_000_000_000_000_000;
const PPB: u64 = 1_000_000_000;
const MAX_DRAWS: usize = 10_000;

// U = 1 - (1/20)^(1/n). Compare 20*((b-a)/b)^n with 1.
// After k iterations [lo,hi] encloses SCALE*((b-a)/b)^k. All multiplications
// fit u128 even at b=u64::MAX. An unresolved interval earns no credit.
fn compare(n: usize, a: u64, b: u64) -> Result<Ordering, &'static str> {
    if n == 0 || n > MAX_DRAWS || b == 0 || a > b {
        return Err("unsupported count or probability");
    }
    let factor = u128::from(b - a);
    let divisor = u128::from(b);
    if n == 1 {
        return Ok((20 * factor).cmp(&divisor));
    }
    let (mut lo, mut hi) = (SCALE, SCALE);
    for _ in 0..n {
        lo = lo * factor / divisor;
        hi = (hi * factor).div_ceil(divisor);
    }
    if 20 * hi < SCALE {
        Ok(Ordering::Less)
    } else if 20 * lo > SCALE {
        Ok(Ordering::Greater)
    } else if lo == hi {
        Ok(Ordering::Equal)
    } else {
        Err("insufficient precision for threshold")
    }
}

fn below(n: usize, a: u64, b: u64, op: &str) -> Result<bool, &'static str> {
    let order = compare(n, a, b)?;
    match op {
        "<" => Ok(order.is_lt()),
        "<=" => Ok(order.is_le()),
        _ => Err("unknown comparator"),
    }
}

// A bracket one part per billion wide is for reporting only.
fn bracket(n: usize) -> Result<(u64, u64), &'static str> {
    let (mut lo, mut hi) = (0, PPB);
    while hi - lo > 1 {
        let mid = (hi + lo) / 2;
        match compare(n, mid, PPB)? {
            Ordering::Greater => lo = mid,
            Ordering::Less => hi = mid,
            Ordering::Equal => return Ok((mid, mid)),
        }
    }
    Ok((lo, hi))
}

type Row = BTreeMap<String, TomlValue>;
fn num(t: &Row, k: &str) -> Result<u64, &'static str> {
    t.get(k)
        .and_then(TomlValue::as_i128)
        .and_then(|n| u64::try_from(n).ok())
        .ok_or("missing or overflowing count")
}
fn pin<'a>(t: &'a Row, k: &str) -> Result<&'a str, &'static str> {
    str_of(t, k)
        .filter(|d| is_hex64(d) && d.bytes().any(|b| b != b'0'))
        .ok_or("missing source or generator digest")
}

#[derive(Debug)]
struct Decision {
    total: usize,
    events: usize,
    lower: u64,
    upper: u64,
    threshold: (u64, u64),
    earned: bool,
}

// M0 only allows an optional, separately registered IID sample for one
// data-firewall family. Human review, fixed plants, repeated worlds and the
// sealer timing experiment have different units and estimands.
fn evaluate(record: &RecordFile, registration: &RecordFile) -> Result<Decision, &'static str> {
    let sample = record
        .doc
        .get("sample")
        .and_then(TomlValue::as_table)
        .ok_or("missing sample")?;
    if record.id != "GATE-DATA-01" {
        return Err("no registered IID zero-event design for this gate");
    }
    if !registration.id.starts_with("AUDIT-")
        || registration.id == record.id
        || !registration.problems.is_empty()
        || !registration.clauses_open.is_empty()
        || pin(sample, "registration")? != registration.digest
    {
        return Err("unregistered sampling");
    }
    let p = registration
        .doc
        .get("sampling_plan")
        .and_then(TomlValue::as_table)
        .ok_or("missing sampling plan")?;
    if str_of(p, "gate") != Some(record.id.as_str())
        || str_of(p, "unit") != Some("firewall-cell")
        || str_of(p, "event") != Some("escape")
        || str_of(p, "confidence") != Some("95%")
        || str_of(p, "selection") != Some("iid-with-replacement")
        || p.get("common_probability").and_then(TomlValue::as_bool) != Some(true)
        || !str_of(p, "justification").is_some_and(|s| !s.trim().is_empty())
    {
        return Err("unsupported unit or missing IID assumptions");
    }
    let family = str_of(p, "family")
        .filter(|s| !s.trim().is_empty())
        .ok_or("missing family")?;
    let generator = pin(p, "generator")?;
    let source = pin(p, "source")?;
    let registered = num(p, "registered_us")?;
    let draws = tables(&record.doc, "draw").map_err(|_| "malformed observations")?;
    let n = draws.len();
    if !(59..=MAX_DRAWS).contains(&n)
        || num(p, "draws")? != n as u64
        || num(sample, "draws")? != n as u64
    {
        return Err("wrong registered draw count");
    }
    let mut seen = BTreeSet::new();
    let mut events = 0;
    for row in draws {
        if !seen.insert(pin(row, "observation")?) {
            return Err("duplicate observation");
        }
        if pin(row, "source")? != source
            || pin(row, "generator")? != generator
            || str_of(row, "family") != Some(family)
            || str_of(row, "unit") != Some("firewall-cell")
            || row.contains_key("world")
        {
            return Err("mixed sampling frame, generator or unit");
        }
        if num(row, "observed_us")? <= registered {
            return Err("registration must precede observations");
        }
        if row
            .get("escape")
            .and_then(TomlValue::as_bool)
            .ok_or("missing event")?
        {
            events += 1;
        }
    }
    if num(sample, "events")? != events as u64 || events != 0 {
        return Err("nonzero or inconsistent escape count");
    }
    let a = num(p, "threshold_num")?;
    let b = num(p, "threshold_den")?;
    let op = str_of(p, "comparator").ok_or("missing comparator")?;
    // Never accept a looser bound than the §32.9 target of 4.95%.
    if u128::from(a) * 10_000 > u128::from(b) * 495 {
        return Err("weakened threshold");
    }
    let earned = below(n, a, b, op)?;
    let (lower, upper) = bracket(n)?;
    Ok(Decision {
        total: n,
        events,
        lower,
        upper,
        threshold: (a, b),
        earned,
    })
}

fn registered<'a>(
    record: &RecordFile,
    records: &'a [RecordFile],
) -> Result<&'a RecordFile, &'static str> {
    let sample = record
        .doc
        .get("sample")
        .and_then(TomlValue::as_table)
        .ok_or("missing sample")?;
    let digest = pin(sample, "registration")?;
    let mut matched = records.iter().filter(|r| r.digest == digest);
    let plan = matched.next().ok_or("unregistered sampling")?;
    if matched.next().is_some() {
        return Err("ambiguous sampling registration");
    }
    Ok(plan)
}

pub(super) fn check(records: &mut [RecordFile]) {
    for i in 0..records.len() {
        if records[i].doc.get("sample").is_none() && records[i].doc.get("draw").is_none() {
            continue;
        }
        let result =
            registered(&records[i], records).map(|r| (r.rel.clone(), evaluate(&records[i], r)));
        let record = &mut records[i];
        let decision = match result {
            Ok((rel, decision)) => {
                record.inputs.push(rel);
                decision
            }
            Err(reason) => Err(reason),
        };
        match decision {
            Ok(d) if d.earned => {}
            Ok(d) => record.problems.push(format!(
                "unearned sampled bound: {}/{} upper in [{},{}] ppb fails {}/{}",
                d.events, d.total, d.lower, d.upper, d.threshold.0, d.threshold.1
            )),
            Err(reason) => record
                .problems
                .push(format!("inapplicable sampled bound: {reason}")),
        }
    }
}

/// Conditional arithmetic only. Compare to the independent integer implementation
/// in planning/plan_parts/tools/p6_gate_arith.py --strict-bounds.
pub(super) fn examples() -> Result<String, &'static str> {
    let mut rows = Vec::new();
    let mut failed = 0;
    for (n, a, b, printed) in [
        (20, 139, 1000, "13.9%"),
        (24, 117, 1000, "11.7%"),
        (25, 113, 1000, "11.3%"),
        (30, 95, 1000, "9.5%"),
        (59, 495, 10000, "4.95%"),
        (60, 49, 1000, "4.9%"),
        (200, 149, 10000, "1.49%"),
        (299, 997, 100000, "0.997%"),
        (300, 99, 10000, "0.99%"),
        (301, 99, 10000, "0.99%"),
    ] {
        let pass = below(n, a, b, "<")?;
        let (lo, hi) = bracket(n)?;
        if !pass {
            failed += 1;
        }
        rows.push(format!(r#"{{"n":{n},"events":0,"printed":"{printed}","comparison":"<","numerator":{a},"denominator":{b},"lo_ppb":{lo},"hi_ppb":{hi},"below":{pass}}}"#));
    }
    Ok(format!(
        "{{\"confidence\":\"95%\",\"conditional_iid\":true,\"unearned\":{failed},\"examples\":[{}]}}\n",
        rows.join(",")
    ))
}

// Synthetic controls are isolated by wp37's fresh-copy sandbox. The verifier
// reads these through exactly the same route as any submitted gate record.
const PLAN_PATH: &str = "gate_records/AUDIT-BOUND-CONTROL.toml";
const SAMPLE_PATH: &str = "gate_records/GATE-DATA-01-bound-control.toml";
pub(crate) const PROBES: &[(&str, usize, &str)] = &[
    ("exact-battery", 59, "exact-only"),
    ("rounded-overclaim", 59, "inequality-failed"),
    ("registered-control", 60, "conditional-pass"),
    ("adaptive", 60, "inapplicable"),
    ("duplicate", 60, "inapplicable"),
    ("one-event", 60, "inapplicable"),
];

pub(crate) fn source_pin() -> String {
    b3(b"fdcare:synthetic:firewall-family:unit-test")
}
pub(crate) fn generator_pin() -> String {
    b3(b"fdcare:synthetic:draw-control:v1")
}

fn fixture(case: &str, n: usize) -> (String, String) {
    let source = source_pin();
    let generator = generator_pin();
    let selection = if case == "adaptive" {
        "adaptive-review"
    } else {
        "iid-with-replacement"
    };
    let plan = format!(
        r#"[gate]
id = "AUDIT-BOUND-CONTROL"
milestone = "M0"
version = 1
owner = "test-only"
bead = "fdc-program-upi.1.111"
effect = "Blocks"
outcome = "Passed"
arithmetic = "synthetic design control only"
command = "xtask wp37-m0 gate-bound-precision {case}"
log_path = "target/test-logs/gate-bound-precision.jsonl"

[sampling_plan]
gate = "GATE-DATA-01"
unit = "firewall-cell"
family = "synthetic-control"
event = "escape"
confidence = "95%"
selection = "{selection}"
common_probability = true
justification = "Conditional arithmetic control only. This fixture confers no live evidence."
generator = "{generator}"
source = "{source}"
registered_us = 100
draws = {n}
threshold_num = 495
threshold_den = 10000
comparator = "<"
"#
    );
    let events = usize::from(case == "one-event");
    let mut raw = format!(
        r#"[gate]
id = "GATE-DATA-01"
milestone = "M0"
version = 1
owner = "test-only"
bead = "fdc-program-upi.1.111"
effect = "Blocks"
outcome = "{}"
arithmetic = "synthetic control: {events}/{n} escapes"
command = "xtask wp37-m0 gate-bound-precision {case}"
log_path = "target/test-logs/gate-bound-precision.jsonl"
licenses = "ExactFixtures only"
"#,
        if events == 0 {
            "Passed"
        } else {
            "FailedMachinery"
        }
    );
    if case != "exact-battery" {
        let _ = writeln!(
            raw,
            "\n[sample]\nregistration = \"{}\"\ndraws = {n}\nevents = {events}",
            b3(plan.as_bytes())
        );
        for i in 0..n {
            let index = if i == 1 && case == "duplicate" { 0 } else { i };
            let observation = b3(format!("synthetic-draw-{index}").as_bytes());
            let _ = writeln!(
                raw,
                r#"
[[draw]]
unit = "firewall-cell"
family = "synthetic-control"
observation = "{observation}"
source = "{source}"
generator = "{generator}"
observed_us = {}
escape = {}"#,
                101 + i,
                i < events
            );
        }
    }
    (plan, raw)
}

pub(crate) fn probe(root: &Path, case: &str) -> Result<String, String> {
    let &(_, n, _) = PROBES
        .iter()
        .find(|p| p.0 == case)
        .ok_or("unknown bound case")?;
    let (plan, raw) = fixture(case, n);
    for (rel, body) in [(PLAN_PATH, plan), (SAMPLE_PATH, raw)] {
        let path = root.join(rel);
        let mut file = fs::File::create_new(path).map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut file, body.as_bytes()).map_err(|e| e.to_string())?;
    }
    let bundle = build(root).map_err(|v| format!("control build: {v:?}"))?;
    let rendered = render(&bundle);
    write_file(root, BUNDLE_PATH, &rendered)?;
    let report = verify(root, BUNDLE_PATH);
    if !report.violations.is_empty() {
        return Err(format!("control verify: {:?}", report.violations));
    }
    let mut errors = Vec::new();
    let records = list_m0_records(root, &mut errors);
    if !errors.is_empty() {
        return Err(format!("record errors: {errors:?}"));
    }
    let row = records
        .iter()
        .find(|r| r.rel == SAMPLE_PATH)
        .ok_or("missing control")?;
    let verdict = if row.doc.get("sample").is_none() {
        "exact-only"
    } else {
        match registered(row, &records).and_then(|p| evaluate(row, p)) {
            Ok(d) if d.earned => "conditional-pass",
            Ok(_) => "inequality-failed",
            Err(_) => "inapplicable",
        }
    };
    let claim = bundle
        .claims
        .iter()
        .find(|c| c.id == "EXIT-M0-1")
        .ok_or("missing exit 1")?;
    let blocked = claim.missing.iter().any(|s| s.contains(SAMPLE_PATH));
    if !claim.evidence.contains(&row.digest)
        || blocked != matches!(verdict, "inequality-failed" | "inapplicable")
    {
        return Err("claim map disagrees with control record".into());
    }
    let forensic = if matches!(verdict, "conditional-pass" | "inequality-failed") {
        let (lo, hi) = bracket(n)?;
        format!(r#","lo_ppb":{lo},"hi_ppb":{hi}"#)
    } else {
        String::new()
    };
    let selection = match case {
        "exact-battery" => "enumerated",
        "adaptive" => "adaptive-review",
        _ => "iid-with-replacement",
    };
    Ok(format!(
        r#"{{"synthetic":true,"decision":"{verdict}","source":"{}","generator":"{}","unit":"firewall-cell","selection":"{selection}","events":{},"draws":{n},"confidence":"95%","printed":"4.95%","comparison":"<","exact_battery":"{}","record_digest":"{}","verified_bundle":"{}","blocked":{blocked}{forensic}}}
"#,
        source_pin(),
        generator_pin(),
        usize::from(case == "one-event"),
        if row.problems.is_empty() {
            "passed"
        } else {
            "failed"
        },
        row.digest,
        report.digest
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn certified_bound_resolves_neighbors_equality_and_overflow() {
        assert_eq!(below(1, 19, 20, "<"), Ok(false));
        assert_eq!(below(1, 19, 20, "<="), Ok(true));
        assert_eq!(bracket(1), Ok((950_000_000, 950_000_000)));
        for (minimum, a, b) in [
            (21, 139, 1000),
            (25, 117, 1000),
            (31, 95, 1000),
            (60, 495, 10000),
            (302, 99, 10000),
        ] {
            assert_eq!(below(minimum - 1, a, b, "<"), Ok(false));
            assert_eq!(below(minimum, a, b, "<"), Ok(true));
        }
        for (n, a, b) in [(25, 113, 1000), (60, 49, 1000), (299, 997, 100000)] {
            assert_eq!(below(n, a, b, "<"), Ok(true));
        }
        for (n, a, b) in [
            (0, 1, 10),
            (1, 0, 0),
            (100, 2, 1),
            (usize::MAX, 1, u64::MAX),
        ] {
            assert!(compare(n, a, b).is_err());
        }
        assert!(below(59, 495, 10000, "~").is_err());
        assert_eq!(compare(301, u64::MAX, u64::MAX), Ok(Ordering::Less));
        assert_eq!(compare(301, 0, u64::MAX), Ok(Ordering::Greater));
        assert_eq!(bracket(301), Ok((9_903_235, 9_903_236)));
        assert_eq!(bracket(59), Ok((49_507_609, 49_507_610)));
    }

    fn read(path: &str, text: &str) -> RecordFile {
        records::parse(path, text, parse_toml(text).unwrap())
            .unwrap()
            .unwrap()
    }

    fn assess(plan: &str, row: &str) -> Result<Decision, &'static str> {
        evaluate(&read(SAMPLE_PATH, row), &read(PLAN_PATH, plan))
    }

    #[test]
    fn count_success_and_population_credit_are_separate() {
        for &(case, n, want) in PROBES {
            let (plan, raw) = fixture(case, n);
            let mut records = vec![read(PLAN_PATH, &plan), read(SAMPLE_PATH, &raw)];
            let old = records[1].problems.clone();
            let original = records[1].digest.clone();
            check(&mut records);
            assert_eq!(records[1].digest, original);
            assert_eq!(
                records[1].problems.len(),
                old.len() + usize::from(matches!(want, "inequality-failed" | "inapplicable")),
                "{case}"
            );
            if want == "exact-only" {
                assert!(records[1].inputs.is_empty());
            } else {
                assert_eq!(records[1].inputs, [PLAN_PATH]);
            }
            if case == "one-event" {
                assert!(!old.is_empty());
            }
        }
    }

    #[test]
    fn unsupported_or_post_hoc_samples_stay_unearned() {
        let (plan, raw) = fixture("registered-control", 60);
        let digest = b3(plan.as_bytes());
        assert!(assess(&plan, &raw).unwrap().earned);
        for (from, to) in [
            ("draws = 60", "draws = 59"),
            ("draws = 60", "draws = 61"),
            ("registered_us = 100", "registered_us = 101"),
            ("firewall-cell", "shopper-call"),
            ("GATE-DATA-01", "GATE-FTC-01"),
            ("common_probability = true", "common_probability = false"),
            ("iid-with-replacement", "stratified"),
            ("threshold_den = 10000", "threshold_den = 0"),
            (
                "threshold_den = 10000",
                "threshold_den = 18446744073709551616",
            ),
            ("threshold_num = 495", "threshold_num = 496"),
            ("95%", "90%"),
        ] {
            let altered = plan.replace(from, to);
            assert_ne!(altered, plan);
            let repinned = raw.replace(&digest, &b3(altered.as_bytes()));
            assert!(assess(&altered, &repinned).is_err(), "{from} -> {to}");
        }
        let generator = generator_pin();
        let other = b3(b"mixed-generator");
        for (from, to) in [
            (generator.as_str(), other.as_str()),
            (digest.as_str(), other.as_str()),
            ("GATE-DATA-01", "GATE-SEAL-01"),
            ("GATE-DATA-01", "GATE-FTC-01"),
            ("observed_us = 101", "observed_us = 100"),
            ("family = \"synthetic-control\"", "family = \"other\""),
            ("escape = false", "escape = true"),
            (
                "unit = \"firewall-cell\"",
                "world = \"same\"\nunit = \"firewall-cell\"",
            ),
            ("draws = 60", "draws = 61"),
        ] {
            let altered = raw.replacen(from, to, 1);
            assert_ne!(raw, altered);
            assert!(assess(&plan, &altered).is_err(), "{from}");
        }
        let record = read(SAMPLE_PATH, &raw);
        assert!(registered(&record, &[]).is_err());
        assert!(registered(&record, &[read(PLAN_PATH, &plan), read(PLAN_PATH, &plan)]).is_err());
    }
}
