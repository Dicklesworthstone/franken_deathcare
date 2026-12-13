//! Interpret M0 gate records without changing the frozen bundle wire.
//! The bytes a producer attested to are separate from a subsequent bundle hash.
use super::*;

const ROUTE: &str = "GATE-LAW-VERIFIER-00";
const OWNER: &str = "AUDIT-OWNER-M0";
const OWNER_DOC: &str = "planning/audits/owner-m0-2026-11-29.md";
const VERBS: &str = "registries/verbs.toml";

#[derive(Debug, Clone)]
pub(super) struct RecordFile {
    pub rel: String,
    pub id: String,
    pub digest: String,
    pub clauses_open: Vec<String>,
    pub command: String,
    pub log_path: String,
    pub doc: TomlDocument,
    pub inputs: Vec<String>,
    pub problems: Vec<String>,
    pub binding: Option<Result<(), String>>,
}

fn required<'a>(gate: &'a BTreeMap<String, TomlValue>, key: &str) -> Result<&'a str, String> {
    let value = req_str(gate, "gate", key)?;
    if value.trim().is_empty() || value.chars().any(char::is_control) {
        return Err(format!("gate.{key} must be nonempty single-line text"));
    }
    Ok(value)
}

pub(super) fn parse(
    rel: &str,
    text: &str,
    doc: TomlDocument,
) -> Result<Option<RecordFile>, String> {
    let gate = doc
        .get("gate")
        .and_then(TomlValue::as_table)
        .ok_or("missing [gate]")?;
    let id = required(gate, "id")?;
    let milestone =
        Milestone::parse(required(gate, "milestone")?).ok_or("unknown gate milestone")?;
    if milestone != Milestone::M0 {
        return Ok(None);
    }
    if id == AUDIT_ID {
        return if rel == format!("gate_records/{AUDIT_ID}.toml") {
            Ok(None)
        } else {
            Err("misplaced self-referential audit record".into())
        };
    }
    if !matches!(
        gate.get("version").and_then(TomlValue::as_usize),
        Some(1 | 2)
    ) {
        return Err("missing or unsupported gate.version".into());
    }
    for key in ["bead", "owner", "arithmetic"] {
        required(gate, key)?;
    }
    let command = required(gate, "command")?;
    let log_path = required(gate, "log_path")?;
    if !log_path.starts_with("target/test-logs/")
        || !log_path.ends_with(".jsonl")
        || log_path
            .split('/')
            .any(|part| matches!(part, "" | "." | ".."))
    {
        return Err("gate.log_path must name a normalized JSONL test log".into());
    }
    let mut clauses_open = Vec::new();
    if gate.contains_key("clauses_open") {
        for clause in str_array(gate, "gate", "clauses_open")? {
            let allowed = match id {
                "GATE-TAPE-01" => matches!(clause, "a" | "b" | "c" | "d" | "e" | "f" | "g"),
                "AUDIT-INGEST-AIRLOCK" => clause == "receipts",
                _ => clause.len() == 1 && clause.bytes().all(|c| c.is_ascii_lowercase()),
            };
            if !allowed || clauses_open.iter().any(|s| s == clause) {
                return Err(format!("unknown or duplicate {id} clause {clause:?}"));
            }
            clauses_open.push(clause.to_owned());
        }
    }
    let mut problems = Vec::new();
    let outcome = required(gate, "outcome")?;
    let effect = required(gate, "effect")?;
    if id == ROUTE {
        if !matches!(outcome, "Selected" | "Passed")
            || !matches!(effect, "sel" | "Selects")
            || !matches!(str_of(gate, "route"), Some("SyntheticAssumed" | "Verified"))
            || !command
                .split_whitespace()
                .any(|token| token == "check-verifier-route")
        {
            problems.push("does not select an admissible law verifier route".into());
        }
    } else {
        if outcome != "Passed" {
            problems.push(format!("records outcome {outcome:?}"));
        }
        if effect != "Blocks" && !(effect.starts_with("Blocks (") && effect.ends_with(')')) {
            problems.push("does not have the required Blocks effect".into());
        }
    }
    Ok(Some(RecordFile {
        rel: rel.into(),
        id: id.into(),
        digest: b3(text.as_bytes()),
        clauses_open,
        command: command.into(),
        log_path: log_path.into(),
        doc,
        problems,
        inputs: Vec::new(),
        binding: None,
    }))
}

pub(super) fn is_surface(id: &str) -> bool {
    matches!(
        id,
        "GATE-PARITY-DC-01" | "GATE-ENV-DC-01" | "E2E-ORIENTATION-M0" | "E2E-WORLD-BINDING"
    )
}

// A current surface receipt is scoped to the code, golden bytes, policy,
// schema and build environment that the producer actually exercised.
fn surface_files(root: &Path) -> Result<Vec<String>, Violation> {
    let mut paths: Vec<String> = ["Cargo.toml", "xtask/Cargo.toml", PLAN_PART]
        .into_iter()
        .map(String::from)
        .collect();
    for dir in [
        "crates",
        "registries",
        "goldens",
        "xtask/src",
        "xtask/tests",
    ] {
        walk_files(root, dir, &mut paths)?;
    }
    paths.retain(|s| !s.split('/').any(|p| p == "target"));
    paths.sort();
    Ok(paths)
}

fn surface_digest(
    paths: &[String],
    files: &BTreeMap<String, BundleFile>,
    environment: &str,
) -> String {
    let mut bytes = format!("fdcare:m0:surface:1\n{environment}\n");
    for path in paths {
        if let Some(f) = files.get(path) {
            let _ = writeln!(bytes, "{path}\0{}", f.blake3);
        }
    }
    b3(bytes.as_bytes())
}

// Hash the command, effect, arithmetic, log path and all other assertions
// before the producer attaches its checkout and result bindings.
fn payload_digest(doc: &TomlDocument) -> String {
    let mut payload = doc.clone();
    payload.root.remove("qualification");
    canonical_digest(&payload).to_hex()
}

fn check_surface(r: &RecordFile, inputs: &str, verbs: &str, active: usize) -> Result<(), String> {
    let q = r
        .doc
        .get("qualification")
        .and_then(TomlValue::as_table)
        .ok_or("missing qualification")?;
    for (key, expected) in [
        ("inputs", inputs),
        ("verbs", verbs),
        ("payload", &payload_digest(&r.doc)),
    ] {
        if str_of(q, key) != Some(expected) {
            return Err(format!("stale {key} digest"));
        }
    }
    if q.get("active_verbs").and_then(TomlValue::as_usize) != Some(active) || active == 0 {
        return Err("wrong active verb denominator".into());
    }
    if !str_of(q, "log_digest").is_some_and(|s| is_hex64(s) && s.bytes().any(|b| b != b'0')) {
        return Err("missing producer log digest".into());
    }
    let (check, unit, denominator) = match r.id.as_str() {
        "GATE-PARITY-DC-01" => ("check-parity", "wired_leaves", active),
        "GATE-ENV-DC-01" => ("check-envelopes", "envelope_goldens", active),
        "E2E-ORIENTATION-M0" => (
            "orientation-m0",
            "steps",
            crate::e2e::find_script("orientation-m0")
                .map_err(|_| "missing orientation script")?
                .steps
                .len(),
        ),
        "E2E-WORLD-BINDING" => (
            "world-binding",
            "steps",
            crate::e2e::find_script("world-binding")
                .map_err(|_| "missing world script")?
                .steps
                .len(),
        ),
        _ => return Err("unknown surface check".into()),
    };
    let test = match check {
        "check-parity" => "cli_parity_e2e".to_owned(),
        other => format!("{}_e2e", other.replace('-', "_")),
    };
    if !r.command.split("&&").any(|cmd| {
        let tokens: Vec<_> = cmd.split_whitespace().collect();
        tokens.windows(2).any(|w| w == ["-p", "xtask"])
            && match tokens.as_slice() {
                ["cargo", "test", ..] => tokens.windows(2).any(|w| w == ["--test", test.as_str()]),
                ["cargo", "run", ..] => {
                    tokens.windows(2).any(|w| w == ["--", check])
                        || tokens.windows(3).any(|w| w == ["--", "e2e", check])
                }
                _ => false,
            }
    }) {
        return Err(format!("command does not produce {check}"));
    }
    let arithmetic = r
        .doc
        .get_path(&["gate", "arithmetic"])
        .and_then(TomlValue::as_str);
    let expected = format!("{unit}={denominator}/{denominator}, failures=0");
    if arithmetic != Some(expected.as_str())
        || str_of(q, "unit") != Some(unit)
        || q.get("passed").and_then(TomlValue::as_usize) != Some(denominator)
        || q.get("total").and_then(TomlValue::as_usize) != Some(denominator)
        || q.get("failures").and_then(TomlValue::as_usize) != Some(0)
    {
        return Err(format!("incomplete {unit} coverage"));
    }
    Ok(())
}

pub(super) fn bind(
    root: &Path,
    records: &mut [RecordFile],
    files: &mut BTreeMap<String, BundleFile>,
    docs: &BTreeMap<String, TomlDocument>,
    environment: &str,
    violations: &mut Vec<Violation>,
) {
    let mut paths = Vec::new();
    if records
        .iter()
        .any(|r| is_surface(&r.id) && r.doc.get("qualification").is_some())
    {
        match surface_files(root) {
            Ok(list) => paths = list,
            Err(e) => violations.push(e),
        }
        for path in &paths {
            if !files.contains_key(path) {
                put(root, files, path, "source", violations);
            }
        }
    }
    let inputs = surface_digest(&paths, files, environment);
    let mut editions = Vec::new();
    if records.iter().any(|r| r.id == ROUTE) {
        if let Err(e) = walk_files(root, crate::verifier_route::EDITIONS_DIR, &mut editions) {
            violations.push(e);
        }
        for path in &editions {
            put(root, files, path, "schema", violations);
        }
    }
    for r in records.iter_mut() {
        if r.id == OWNER {
            let valid = put(root, files, OWNER_DOC, "source", violations).is_some_and(|bytes| {
                let gate = r.doc.get("gate").and_then(TomlValue::as_table);
                gate.is_some_and(|g| {
                    str_of(g, "doc_path") == Some(OWNER_DOC)
                        && str_of(g, "doc_digest").is_some_and(|d| d == b3(&bytes))
                })
            });
            if !valid {
                r.problems
                    .push("does not bind the owner ruling document".into());
            }
            r.inputs.push(OWNER_DOC.into());
        }
        if r.id == ROUTE {
            use crate::verifier_route::{load_editions, parse_record, validate};
            let valid = fs::read_to_string(root.join(&r.rel))
                .ok()
                .filter(|s| b3(s.as_bytes()) == r.digest)
                .and_then(|text| parse_record(&text).ok())
                .zip(load_editions(root).ok())
                .is_some_and(|(record, editions)| validate(&record, &editions).is_empty());
            if !valid {
                r.problems
                    .push("fails the verifier route and edition check".into());
            }
            r.inputs.clone_from(&editions);
        }
        if is_surface(&r.id) && r.doc.get("qualification").is_some() {
            r.inputs.clone_from(&paths);
            r.binding = Some(
                docs.get(VERBS)
                    .ok_or_else(|| "missing verbs registry".to_string())
                    .and_then(|doc| {
                        let inventory = crate::scope::command_scope::assess(doc);
                        if !inventory.digest_valid || !inventory.defects.is_empty() {
                            return Err("invalid verbs registry".into());
                        }
                        check_surface(
                            r,
                            &inputs,
                            &canonical_digest(doc).to_hex(),
                            inventory.active + inventory.extras,
                        )
                    }),
            );
        }
    }
}

pub(super) fn surface_gaps(id: &str, records: &[&RecordFile]) -> Vec<String> {
    let current: Vec<_> = records
        .iter()
        .filter_map(|r| r.binding.as_ref().map(|b| (*r, b)))
        .collect();
    let [(record, result)] = current.as_slice() else {
        return vec![format!(
            "{id}: expected one current surface receipt, found {}",
            current.len()
        )];
    };
    if let Err(reason) = result {
        return vec![format!("{id}: {} {reason}", record.rel)];
    }
    let history: Vec<_> = records
        .iter()
        .filter(|r| r.rel != record.rel)
        .map(|r| r.digest.as_str())
        .collect();
    let links = record
        .doc
        .get("qualification")
        .and_then(TomlValue::as_table)
        .and_then(|q| str_array(q, "qualification", "supersedes").ok());
    if links.as_ref() != Some(&history) {
        return vec![format!(
            "{id}: superseded inputs must match the ordered historical records"
        )];
    }
    Vec::new()
}

// Logs are local and replaceable at M0. Compare a log only to its named producer.
// A missing log changes this diagnostic, never a historical outcome or bundle hash.
fn local_log(root: &Path, r: &RecordFile) -> &'static str {
    let raw = match fs::read_to_string(root.join(&r.log_path)) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return "missing",
        Err(_) => return "unreadable",
    };
    let Some(q) = r.doc.get("qualification").and_then(TomlValue::as_table) else {
        return "unbound";
    };
    let Some(expected) = str_of(q, "log_digest") else {
        return "unbound";
    };
    if !matches!(r.binding, Some(Ok(()))) {
        return "stale";
    }
    let Ok((steps, summary)) = crate::e2e::parse_test_log(&raw) else {
        return "not-verified-e2e";
    };
    let Some(name) = summary.test.strip_prefix("e2e:") else {
        return "wrong-script";
    };
    let Ok(script) = crate::e2e::find_script(name) else {
        return "wrong-script";
    };
    if !matches!(
        (r.id.as_str(), name),
        ("E2E-ORIENTATION-M0", "orientation-m0")
            | ("E2E-WORLD-BINDING", "world-binding")
            | ("GATE-PARITY-DC-01", "cli-parity")
            | ("GATE-ENV-DC-01", "m0-reads-core")
    ) {
        return "wrong-script";
    }
    if summary.log_digest != expected
        || summary.world_id != script.world_id
        || summary.seed != script.seed
        || summary.passed != script.steps.len()
        || summary.failed != 0
        || summary.steps != steps.len()
        || !summary.failed_assertions.is_empty()
        || steps.len() != script.steps.len()
    {
        return "mismatch";
    }
    for (step, spec) in steps.iter().zip(&script.steps) {
        if step.test != summary.test
            || step.world_id != summary.world_id
            || step.seed != summary.seed
            || step.step != spec.name
            || step.command != spec.argv
            || step.exit_code != spec.expect.exit
            || step.refusal_code.as_deref() != spec.expect.refusal.as_ref().map(|r| r.as_str())
            || step.result != crate::e2e::StepResult::Pass
            || step.assertions.is_empty()
            || step.assertions.iter().any(|a| !a.ok)
        {
            return "mismatch";
        }
    }
    "matches-bound-script"
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", json_escape(s))
}

pub(super) fn inspect(root: &Path, logs: bool) -> Result<String, String> {
    let mut errors = Vec::new();
    let mut records = list_m0_records(root, &mut errors);
    let bundle = build(root).map_err(|v| {
        v.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    })?;
    let text = render(&bundle);
    let report = verify_text(root, BUNDLE_PATH, &text);
    errors.extend(report.violations);
    let mut files: BTreeMap<_, _> = bundle
        .files
        .iter()
        .map(|f| (f.path.clone(), f.clone()))
        .collect();
    let mut docs = BTreeMap::new();
    let raw = fs::read_to_string(root.join(VERBS)).map_err(|e| e.to_string())?;
    docs.insert(VERBS.into(), parse_toml(&raw).map_err(|e| e.to_string())?);
    bind(
        root,
        &mut records,
        &mut files,
        &docs,
        &bundle.environment,
        &mut errors,
    );
    if let Some(first) = errors.first() {
        return Err(first.to_string());
    }
    if records.len() != bundle.scripts.len()
        || records
            .iter()
            .any(|r| files.get(&r.rel).is_none_or(|f| f.blake3 != r.digest))
    {
        return Err("records changed during evidence inspection".into());
    }
    let tape_records: Vec<_> = records.iter().filter(|r| r.id == "GATE-TAPE-01").collect();
    let tape = tape::gaps(&tape_records);
    let missing: Vec<_> = bundle
        .claims
        .iter()
        .filter(|c| c.status.is_none())
        .map(|c| {
            let why = c
                .missing
                .iter()
                .map(|m| quoted(m))
                .collect::<Vec<_>>()
                .join(",");
            format!("{}:[{}]", quoted(&c.id), why)
        })
        .collect();
    let paths: BTreeSet<_> = records.iter().map(|r| &r.log_path).collect();
    let mut out = format!(
        "{{\"verified_rebuild\":true,\"bundle_digest\":{},\"environment\":{},\"criteria\":{},\"records\":{},\"log_paths\":{},\"open\":{{{}}},\"tape\":[{}]",
        quoted(&report.digest),
        quoted(&bundle.environment),
        bundle.claims.len(),
        records.len(),
        paths.len(),
        missing.join(","),
        tape.iter().map(|s| quoted(s)).collect::<Vec<_>>().join(",")
    );
    // Also expose the input identity before any current receipt is filed.
    // Computing it does not award a claim or synthesize a producer result.
    let audits: Vec<_> = records.iter().filter(|r| r.id == "AUDIT-INGEST-AIRLOCK").collect();
    let audit = match audits.as_slice() {
        [record] => record.doc.get("gate").and_then(TomlValue::as_table),
        _ => None,
    };
    let ingest = crate::stack::readmission::inspect(root, audit);
    let _ = write!(out, ",\"ingest_inputs\":{ingest}");
    let candidate = surface_files(root).map_err(|e| e.to_string())?;
    for path in &candidate {
        if !files.contains_key(path) {
            put(root, &mut files, path, "source", &mut errors);
        }
    }
    if let Some(first) = errors.first() {
        return Err(first.to_string());
    }
    let _ = write!(
        out,
        ",\"surface_inputs\":{}",
        quoted(&surface_digest(&candidate, &files, &bundle.environment))
    );
    if logs {
        let states = records
            .iter()
            .map(|r| format!("{}:{}", quoted(&r.rel), quoted(local_log(root, r))))
            .collect::<Vec<_>>();
        let _ = write!(out, ",\"local_logs\":{{{}}}", states.join(","));
    }
    out.push_str("}\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: &str = include_str!("../../../gate_records/GATE-PARITY-DC-01.toml");
    const TAPE: &str = include_str!("../../../gate_records/GATE-TAPE-01.toml");

    fn read(raw: &str) -> Result<RecordFile, String> {
        parse("gate_records/test.toml", raw, parse_toml(raw).unwrap())?.ok_or("missing gate".into())
    }

    #[test]
    fn record_fields_and_clause_vectors_are_typed() {
        for key in [
            "id",
            "version",
            "bead",
            "owner",
            "milestone",
            "arithmetic",
            "effect",
            "command",
            "log_path",
            "outcome",
        ] {
            let prefix = format!("{key} = ");
            let line = BASE.lines().find(|line| line.starts_with(&prefix)).unwrap();
            for replacement in [
                "",
                "bad_key = true",
                &format!("{prefix}\"\""),
                &format!("{prefix}false"),
            ] {
                assert!(read(&BASE.replacen(line, replacement, 1)).is_err(), "{key}");
            }
        }
        for malformed in ["true", "[1]", "[\"c\", \"c\"]", "[\"h\"]", "[\"g\", 0]"] {
            let raw = TAPE.replace("[\"b\", \"c\", \"g\"]", malformed);
            assert_ne!(raw, TAPE);
            assert!(read(&raw).is_err(), "{malformed}");
        }
        assert!(
            !read(&BASE.replace("\"Passed\"", "\"Selected\""))
                .unwrap()
                .problems
                .is_empty()
        );
        assert!(
            !read(&BASE.replace("\"Blocks\"", "\"Records\""))
                .unwrap()
                .problems
                .is_empty()
        );
    }

    fn receipt(inputs: &str, verbs: &str, active: usize) -> RecordFile {
        let old = BASE
            .lines()
            .find(|s| s.starts_with("arithmetic = "))
            .unwrap();
        let raw = BASE.replace(
            old,
            &format!("arithmetic = \"wired_leaves={active}/{active}, failures=0\""),
        );
        let payload = payload_digest(&parse_toml(&raw).unwrap());
        let text = format!(
            r#"{raw}
[qualification]
inputs = "{inputs}"
verbs = "{verbs}"
payload = "{payload}"
active_verbs = {active}
unit = "wired_leaves"
passed = {active}
total = {active}
failures = 0
supersedes = []
log_digest = "{}"
"#,
            b3(b"synthetic-log")
        );
        read(&text).unwrap()
    }

    #[test]
    fn receipt_requires_command_code_environment_registry_golden_and_arithmetic() {
        let mut files = BTreeMap::new();
        let paths = vec![
            "crates/fdcare-cli/src/main.rs".to_owned(),
            "goldens/manifest.toml".to_owned(),
        ];
        for p in &paths {
            files.insert(
                p.clone(),
                BundleFile {
                    path: p.clone(),
                    kind: "source",
                    blake3: b3(p.as_bytes()),
                },
            );
        }
        let env = b3(b"env");
        let inputs = surface_digest(&paths, &files, &env);
        let verbs = b3(b"registry");
        let r = receipt(&inputs, &verbs, 55);
        assert!(check_surface(&r, &inputs, &verbs, 55).is_ok());
        assert!(check_surface(&r, &inputs, &b3(b"new registry"), 55).is_err());
        assert!(check_surface(&r, &inputs, &verbs, 56).is_err());
        assert!(
            check_surface(
                &r,
                &surface_digest(&paths, &files, &b3(b"new toolchain")),
                &verbs,
                55
            )
            .is_err()
        );
        for p in &paths {
            let mut altered = files.clone();
            altered.get_mut(p).unwrap().blake3 = b3(b"changed");
            assert!(
                check_surface(&r, &surface_digest(&paths, &altered, &env), &verbs, 55).is_err()
            );
            altered.remove(p);
            assert!(
                check_surface(&r, &surface_digest(&paths, &altered, &env), &verbs, 55).is_err()
            );
        }
        let mut wrong = r.clone();
        wrong.command = "cargo test -p xtask --test unrelated".into();
        assert!(check_surface(&wrong, &inputs, &verbs, 55).is_err());
        for field in ["command", "effect", "arithmetic", "log_path"] {
            let mut wrong = r.clone();
            let Some(TomlValue::Table(g)) = wrong.doc.root.get_mut("gate") else {
                panic!("gate")
            };
            g.insert(field.into(), TomlValue::Str("changed".into()));
            assert!(check_surface(&wrong, &inputs, &verbs, 55).is_err());
        }
    }

    #[test]
    fn shared_paths_do_not_certify_another_producer_or_repair_a_stale_bundle() {
        let root = super::super::tests::scratch("shared-log");
        let mut errors = Vec::new();
        let records = list_m0_records(&root, &mut errors);
        assert!(errors.is_empty());
        let shared: Vec<_> = records
            .iter()
            .filter(|r| r.log_path == "target/test-logs/scope-checks.jsonl")
            .collect();
        assert!(shared.len() >= 3);
        let before = build(&root).unwrap();
        for r in &shared {
            assert_eq!(local_log(&root, r), "missing");
        }
        let log = root.join(&shared[0].log_path);
        fs::create_dir_all(log.parent().unwrap()).unwrap();
        fs::write(&log, "{}\n").unwrap();
        for r in &shared {
            assert_eq!(local_log(&root, r), "unbound");
        }
        assert_eq!(build(&root).unwrap(), before);
        let path = root.join(VERBS);
        let raw = fs::read_to_string(&path).unwrap();
        fs::write(path, format!("{raw}\n# a later checkout\n")).unwrap();
        assert!(
            verify(&root, BUNDLE_PATH)
                .violations
                .iter()
                .any(|v| v.code == "evidence.digest_mismatch" && v.path == VERBS)
        );
        let fresh = build(&root).unwrap();
        assert!(
            fresh.claims[2]
                .missing
                .iter()
                .any(|s| s.contains("GATE-PARITY-DC-01"))
        );
        assert!(
            verify_text(&root, BUNDLE_PATH, &render(&fresh))
                .violations
                .is_empty()
        );
    }
}
