//! Cross-store, cross-process restart test for the five M0 registers.
//! Every native phase exits before the next one opens the partition.
//! Only the lab can make these fixed demonstration writes.
use super::*;
use crate::e2e::{Expect, PathPat, RefusalCode as ExpectedCode, Script, Step};
use crate::m0_reads_custody::{DIR, WORLD, partition_digest};
use RegisterPayload as P;
use history::{Control, MARKER, Trial, op};
use inputs::{DEFECTS, History, SEED, input_id};

mod expected;
mod history;
#[path = "../../../crates/fdcare-world/tests/support/register_restart.rs"]
mod inputs;
mod reads;

type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;
type Evidence = BTreeMap<String, JsonValue>;
const SCRIPT: &str = "register-restart-m0";
const SANDBOX: &str = "sim-register-restart-001";
const ROOT: &str = "wp13/restart";
const ROLE: &str = "wp13-fs+fdcare-lab+fdcare";
const ACTS: &str = "synthetic-sim-demonstration";
const FINISH: [&str; 5] = ["settle", "torn", "interrupt", "republish", "final"];

fn phases() -> impl Iterator<Item = &'static str> {
    std::iter::once("prefix")
        .chain(DEFECTS.map(|d| d.0))
        .chain(FINISH)
}

fn expected_failure(phase: &str) -> Option<(u16, u8)> {
    match phase {
        "interrupt" => Some((235, 8)),
        _ => DEFECTS
            .into_iter()
            .find(|d| d.0 == phase)
            .map(|d| (d.1, d.2)),
    }
}

fn source() -> &'static str {
    static REVISION: OnceLock<String> = OnceLock::new();
    REVISION.get_or_init(inputs::revision)
}

// Commit the harness and the operators' read paths separately from the
// lab's replay certificate. Neither binary links the other executable.
fn read_sources() -> &'static [(&'static str, &'static [u8])] {
    macro_rules! sources {
        ($($file:literal),+) => {
            &[$(($file, include_bytes!(concat!("../../../", $file)))),+]
        };
    }
    sources!(
        "xtask/src/wp13.rs",
        "xtask/src/wp13/restart.rs",
        "xtask/src/wp13/restart/expected.rs",
        "xtask/src/wp13/restart/history.rs",
        "xtask/src/wp13/restart/reads.rs",
        "xtask/src/m0_reads_custody.rs",
        "crates/fdcare-cli/src/custody_read.rs",
        "crates/fdcare-cli/src/custody_read/board.rs",
        "crates/fdcare-cli/src/ledger_read.rs",
        "crates/fdcare-cli/src/store_read.rs",
        "crates/fdcare-cli/src/triage.rs",
        "crates/fdcare-cli/src/triage/custody.rs"
    )
}

fn reader_source() -> &'static str {
    static READERS: OnceLock<String> = OnceLock::new();
    READERS.get_or_init(|| {
        let mut bytes = b"WP13-RESTART-READS\0".to_vec();
        for (name, contents) in read_sources() {
            bytes.extend_from_slice(name.as_bytes());
            bytes.push(0);
            Digest32::blake3(contents).encode_canonical(&mut bytes);
        }
        Digest32::blake3(&bytes).to_hex()
    })
}

fn phase_input(phase: &str, h: &History) -> ResultOf<String> {
    Ok(match phase {
        "prefix" => input_id(&h.prefix),
        "final" => input_id(&h.recovery),
        phase if FINISH.contains(&phase) => input_id(&h.settle),
        name => input_id(&h.change(name)?),
    })
}

fn evidence(phase: &str) -> String {
    format!("{ROOT}/{phase}.json")
}

fn observed(doc: &JsonValue, name: &str, expected: u64) -> ResultOf<u64> {
    json_u64(doc, name)
        .filter(|value| *value == expected)
        .ok_or_else(|| format!("missing or unexpected native {name}").into())
}

pub(crate) fn script() -> Script {
    let h = History::new().expect("fixed register observations");
    let steps = phases()
        .map(|phase| {
            let mut expect = Expect::ok().with_evidence(PathPat::Exact(evidence(phase)));
            if let Some((code, exit)) = expected_failure(phase) {
                expect = expect
                    .with_exit(i32::from(exit))
                    .with_refusal(ExpectedCode::from_u16(code));
            }
            let (records, occupied, balance, available) = match phase {
                "settle" | "republish" => (29, 1, 126_500, 1_500),
                "final" => (32, 2, 126_500, 1_500),
                _ => (16, 1, 4_000, 4_000),
            };
            let mut fields = vec![
                ("/phase", JsonValue::str(phase)),
                ("/world", JsonValue::str(WORLD)),
                ("/seed", JsonValue::Int(SEED.into())),
                ("/role", JsonValue::str(ROLE)),
                ("/acts", JsonValue::str(ACTS)),
                ("/revision", JsonValue::str(source())),
                ("/reader_revision", JsonValue::str(reader_source())),
                (
                    "/input",
                    JsonValue::str(phase_input(phase, &h).expect("one fixed change")),
                ),
                (
                    "/operation",
                    JsonValue::str(
                        op(match phase {
                            "prefix" => 1,
                            "final" => 3,
                            _ => 2,
                        })
                        .0
                        .to_hex(),
                    ),
                ),
                ("/last_complete_records", JsonValue::Int(records)),
                ("/refrigerated", JsonValue::Int(occupied)),
                ("/balance", JsonValue::Int(balance)),
                ("/available", JsonValue::Int(available)),
            ];
            match phase {
                "prefix" => fields.extend([
                    ("/deadlines", JsonValue::Int(2)),
                    ("/empty_cells", JsonValue::Int(1)),
                ]),
                "settle" => fields.extend([
                    ("/reply_bytes", JsonValue::Int(0)),
                    ("/counterexamples", JsonValue::Int(2)),
                    ("/omitted_event_cell", JsonValue::str("CELL-CUST")),
                    ("/stale_summary_cell", JsonValue::str("CELL-TRUST")),
                ]),
                "torn" => fields.push(("/tail_repaired", JsonValue::Bool(true))),
                "interrupt" => fields.extend([
                    ("/published", JsonValue::Int(8)),
                    ("/reads_refused", JsonValue::Int(121)),
                ]),
                "republish" => fields.extend([
                    ("/republished", JsonValue::Int(4)),
                    ("/already_present", JsonValue::Int(23)),
                    ("/again", JsonValue::Int(0)),
                    ("/present_again", JsonValue::Int(27)),
                ]),
                "final" => fields.extend([
                    ("/replayed", JsonValue::Int(32)),
                    ("/unresolved", JsonValue::str("C-1-3")),
                    ("/case_links", JsonValue::Int(2)),
                    ("/changed_cursor", JsonValue::Int(346)),
                    ("/holding_refusal", JsonValue::Int(122)),
                ]),
                _ => fields.push(("/unchanged", JsonValue::Bool(true))),
            }
            if matches!(phase, "settle" | "republish" | "final") {
                fields.push(("/deadlines", JsonValue::Int(i128::from(phase != "final"))));
                fields.push(("/empty_cells", JsonValue::Int(0)));
                fields.push(("/conflict", JsonValue::Int(231)));
                fields.push(("/conflict_exit", JsonValue::Int(6)));
            }
            for (key, value) in fields {
                expect = expect
                    .with_json_path(key, value)
                    .expect("valid restart assertion");
            }
            Step::new(
                phase,
                ["xtask", "wp13-m0", SCRIPT, phase]
                    .map(str::to_owned)
                    .to_vec(),
                expect,
            )
        })
        .collect();
    Script {
        name: SCRIPT.to_owned(),
        description: "Compare WP-13 and native Sim registers across refusals, lost replies and interrupted publication".into(),
        world_id: SANDBOX.to_owned(),seed:SEED,steps,expected_failed_steps:0,golden_log_relpath:None,
    }
}

struct Run<'a> {
    control: Control<'a>,
    lab: PathBuf,
    binary: PathBuf,
    root: PathBuf,
    registries: PathBuf,
}

impl Run<'_> {
    fn call(&self, arm: &str, phase: &str) -> ResultOf<JsonValue> {
        let mut cmd = std::process::Command::new(&self.lab);
        cmd.env_clear()
            .arg("--register-restart-m0")
            .arg(phase)
            .arg(self.root.join(arm).join(DIR));
        match phase {
            "tear" | "republish" => {
                cmd.arg(self.root.join("clean").join(DIR));
            }
            "certify" => {
                cmd.arg(&self.registries);
            }
            _ => {}
        }
        let out = cmd.output()?;
        if !out.status.success() {
            return Err(format!(
                "native {arm} {phase} failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )
            .into());
        }
        if phase == "lose-reply" {
            if !out.stdout.is_empty() {
                return Err("receipt reached the caller".into());
            }
            return Ok(JsonValue::Int(out.stdout.len().try_into()?));
        }
        let doc = parse_json(std::str::from_utf8(&out.stdout)?.trim())?;
        if phase != "interrupt"
            && (json_str(&doc, "world") != Some(WORLD)
                || json_u64(&doc, "seed") != Some(SEED)
                || json_str(&doc, "lab") != Some(source())
                || json_str(&doc, "input")
                    != Some(input_id(&self.control.trial.events.settle).as_str()))
        {
            return Err("lab, inputs, world or seed diverged".into());
        }
        Ok(doc)
    }

    fn compare(&self, arm: &str, phase: &str, n: usize, anchor: &Anchor) -> ResultOf<JsonValue> {
        let doc = self.call(arm, phase)?;
        let expected = self.control.trial.expected(n)?;
        if json_str(&doc, "anchor") != Some(anchor.to_anchor_ref()?.to_string().as_str())
            || json_u64(&doc, "total") != Some(expected.records())
            || json_u64(&doc, "refrigerated") != Some(expected.refrigerated().try_into()?)
            || json_u64(&doc, "available") != Some(expected.available().try_into()?)
            || json_u64(&doc, "balance")
                != Some((expected.principal + expected.available()).try_into()?)
        {
            return Err(format!(
                "{arm} {phase}: native heads, balances or occupancy disagree at cut {n}"
            )
            .into());
        }
        Ok(doc)
    }

    fn audit_reads(
        &self,
        arm: &str,
        n: usize,
        anchor: &Anchor,
        certificate: Option<&JsonValue>,
    ) -> ResultOf<Evidence> {
        reads::check(
            &self.root.join(arm),
            &self.binary,
            anchor,
            &self.control.trial.events.projected(n)?,
            n,
            certificate,
        )
    }

    fn same_partitions(&self) -> ResultOf<()> {
        if partition_digest(&self.root.join("clean"))?
            != partition_digest(&self.root.join("fault"))?
        {
            return Err("clean and recovered native partitions differ byte for byte".into());
        }
        Ok(())
    }

    fn prior(&self, phase: &str) -> ResultOf<JsonValue> {
        let doc = parse_json(&fs::read_to_string(
            self.root.join(format!("{phase}.json")),
        )?)?;
        if json_str(&doc, "revision") != Some(source())
            || json_str(&doc, "reader_revision") != Some(reader_source())
            || json_u64(&doc, "seed") != Some(SEED)
            || json_str(&doc, "phase") != Some(phase)
        {
            return Err("reference cut is from a different run".into());
        }
        Ok(doc)
    }

    fn retry(&self, arm: &str, n: usize, anchor: &Anchor, report: &mut Evidence) -> ResultOf<()> {
        let dir = self.root.join(arm);
        let before = partition_digest(&dir)?;
        let receipt = self.control.retry(n)?;
        let original = receipt.closed_anchor.to_anchor_ref()?.to_string();
        let digest = receipt.opj_record.digest.to_hex();
        let phase = if n == 2 { "retry" } else { "historical" };
        let native = self.compare(arm, phase, n, anchor)?;
        if json_str(&native, "receipt") != Some(original.as_str())
            || json_str(&native, "decision") != Some(digest.as_str())
            || before != partition_digest(&dir)?
        {
            return Err(
                "cold retry, changed request or receipt violated exactly-once publication".into(),
            );
        }
        if n == 2 && original != anchor.to_anchor_ref()?.to_string() {
            return Err("immediate retry lost the settlement anchor".into());
        }
        if arm == "fault" || n == 3 {
            let first = self.prior("settle")?;
            if json_str(&first, "receipt") != Some(original.as_str())
                || json_str(&first, "decision") != Some(digest.as_str())
            {
                return Err("historical retry returned a different decision".into());
            }
        }
        report.insert("decision".into(), JsonValue::str(digest));
        report.insert("receipt".into(), JsonValue::str(original));
        for (key, expected) in [("conflict", 231), ("conflict_exit", 6)] {
            report.insert(
                key.into(),
                JsonValue::Int(observed(&native, key, expected)?.into()),
            );
        }
        Ok(())
    }

    fn phase(&self, phase: &str) -> ResultOf<(i32, String, String)> {
        let trial = self.control.trial;
        let fault = self.root.join("fault");
        let mut report = BTreeMap::new();
        let mut failure = None;
        let mut proposal = input_id(&trial.events.settle);
        let doc = match phase {
            "prefix" => {
                let anchor = self.control.commit(1)?.anchor;
                for arm in ["clean", "fault"] {
                    self.compare(arm, "seed", 1, &anchor)?;
                    self.compare(arm, "prefix", 1, &anchor)?;
                }
                self.same_partitions()?;
                report.extend(self.audit_reads("fault", 1, &anchor, None)?);
                proposal = input_id(&trial.events.prefix);
                self.compare("fault", "prefix", 1, &anchor)?
            }
            "settle" => {
                let cut = self.control.commit(2)?;
                let anchor = cut.anchor;
                let reply_bytes = self.call("clean", "lose-reply")?;
                let settled = self.compare("clean", "settled", 2, &anchor)?;
                self.retry("clean", 2, &anchor, &mut report)?;
                report.extend(self.audit_reads("clean", 2, &anchor, None)?);
                report.insert("reply_bytes".into(), reply_bytes);
                report.insert(
                    "counterexamples".into(),
                    JsonValue::Int(cut.mismatches.len().try_into()?),
                );
                for (name, cell) in cut.mismatches {
                    report.insert(name.into(), JsonValue::str(cell.canonical_id()));
                }
                settled
            }
            "torn" => {
                // The clean arm has already committed the identical next frame.
                // Read the pre-decision cut again in two different lab processes.
                let prefix = self.prior("prefix")?;
                let before = partition_digest(&fault)?;
                let torn = self.call("fault", "tear")?;
                if before == partition_digest(&fault)? {
                    return Err("no partial journal bytes reached disk".into());
                }
                let repaired = self.call("fault", "repair")?;
                let size = json_u64(&torn, "torn")
                    .filter(|n| *n > 0)
                    .ok_or("no abandoned bytes")?;
                if json_u64(&repaired, "abandoned") != Some(size)
                    || before != partition_digest(&fault)?
                    || json_str(&torn, "anchor") != json_str(&prefix, "anchor")
                    || json_str(&repaired, "anchor") != json_str(&prefix, "anchor")
                {
                    return Err("a pre-decision tear changed committed bytes".into());
                }
                report.insert("tail_repaired".into(), JsonValue::Bool(true));
                report.insert("abandoned".into(), JsonValue::Int(size.into()));
                repaired
            }
            "interrupt" => {
                let anchor = self.control.check(2)?.anchor;
                let last = self.call("fault", "prefix")?;
                let cut = self.call("fault", "interrupt")?;
                let published = observed(&cut, "interrupted", 8)?;
                let code = u16::try_from(observed(&cut, "refusal", 235)?)?;
                let exit = u8::try_from(observed(&cut, "exit", 8)?)?;
                if json_str(&last, "anchor") != json_str(&self.prior("prefix")?, "anchor") {
                    return Err("fault did not interrupt the expected publication".into());
                }
                let refused =
                    reads::interrupted(&fault, &self.binary, &anchor, &trial.events.projected(2)?)?;
                report.insert("published".into(), JsonValue::Int(published.into()));
                report.insert("reads_refused".into(), JsonValue::Int(refused.into()));
                failure = Some((code, exit));
                last
            }
            "republish" => {
                let anchor = self.control.check(2)?.anchor;
                let recovered = self.compare("fault", "republish", 2, &anchor)?;
                let again = self.compare("fault", "again", 2, &anchor)?;
                for (doc, key, expected, field) in [
                    (&recovered, "republished", 4, "republished"),
                    (&recovered, "present", 23, "already_present"),
                    (&again, "republished", 0, "again"),
                    (&again, "present", 27, "present_again"),
                ] {
                    report.insert(
                        field.into(),
                        JsonValue::Int(observed(doc, key, expected)?.into()),
                    );
                }
                self.retry("fault", 2, &anchor, &mut report)?;
                report.extend(self.audit_reads("fault", 2, &anchor, None)?);
                self.same_partitions()?;
                recovered
            }
            "final" => {
                let anchor = self.control.commit(3)?.anchor;
                for arm in ["clean", "fault"] {
                    self.compare(arm, "recover-unit", 3, &anchor)?;
                    self.retry(arm, 3, &anchor, &mut report)?;
                    let certificate = self.compare(arm, "certify", 3, &anchor)?;
                    report.extend(self.audit_reads(arm, 3, &anchor, Some(&certificate))?);
                    self.compare(arm, "final", 3, &anchor)?;
                    let digest = json_str(&certificate, "certificate")
                        .ok_or("missing replay certificate")?;
                    report.insert("certificate".into(), JsonValue::str(digest));
                }
                self.same_partitions()?;
                proposal = input_id(&trial.events.recovery);
                self.compare("fault", "final", 3, &anchor)?
            }
            name => {
                let anchor = self.control.check(1)?.anchor;
                let ledger = fault.join(DIR).join("ledger");
                let files = cohort_store_files(&ledger, MARKER)?;
                let (code, exit) = self.control.refuse(name)?;
                let refused = self.compare("fault", name, 1, &anchor)?;
                proposal = json_str(&refused, "proposal")
                    .ok_or("missing proposal digest")?
                    .to_owned();
                if json_u64(&refused, "refusal") != Some(code.into())
                    || json_u64(&refused, "exit") != Some(exit.into())
                    || proposal != phase_input(name, &trial.events)?
                    || Some((code, exit)) != expected_failure(name)
                {
                    return Err(format!("store refusals disagree on {name}").into());
                }
                self.compare("fault", "prefix", 1, &anchor)?;
                self.same_partitions()?;
                if files != cohort_store_files(&ledger, MARKER)? {
                    return Err("refusal changed an evidence file".into());
                }
                report.insert("unchanged".into(), JsonValue::Bool(true));
                failure = Some((code, exit));
                refused
            }
        };
        let mut response = if let Some((code, exit)) = failure {
            let response = catalog_refusal_json(
                code,
                "Sim operation refused at the specified register boundary",
                &[],
            );
            if response.0 != i32::from(exit) {
                return Err("catalog exit differs from observed exit".into());
            }
            let JsonValue::Object(refusal) = parse_json(response.1.trim())? else {
                return Err("catalog refusal missing".into());
            };
            report.extend(refusal);
            response
        } else {
            (0, String::new(), String::new())
        };
        for (src, dst) in [
            ("anchor", "anchor"),
            ("lab", "revision"),
            ("world", "world"),
            ("seed", "seed"),
            ("balance", "balance"),
            ("available", "available"),
            ("refrigerated", "refrigerated"),
            ("total", "last_complete_records"),
        ] {
            let value = doc
                .as_object()
                .and_then(|obj| obj.get(src))
                .ok_or("incomplete native evidence")?;
            report.insert(dst.into(), value.clone());
        }
        let operation = op(match phase {
            "prefix" => 1,
            "final" => 3,
            _ => 2,
        });
        report.insert("operation".into(), JsonValue::str(operation.0.to_hex()));
        report.insert("reader_revision".into(), JsonValue::str(reader_source()));
        report.insert("role".into(), JsonValue::str(ROLE));
        report.insert("phase".into(), JsonValue::str(phase));
        report.insert("acts".into(), JsonValue::str(ACTS));
        report.insert("input".into(), JsonValue::str(proposal));
        response.1 = JsonValue::Object(report).to_canonical_json() + "\n";
        write_sandbox_file(
            &self.root.join(format!("{phase}.json")),
            response.1.as_bytes(),
        )?;
        Ok(response)
    }
}

fn run(
    phase: &str,
    repo: &Path,
    world_dir: &Path,
    binary: Option<&Path>,
) -> ResultOf<(i32, String, String)> {
    let trial = Trial::new()?;
    if CUSTODY_HARM_MARGIN != 0 {
        return Err("custody harm margin changed".into());
    }
    for (path, source) in inputs::sources().iter().chain(read_sources()) {
        if fs::read(repo.join(path))? != *source {
            return Err(format!("candidate source no longer matches {path}").into());
        }
    }
    let root = resolve_sandbox_rel(world_dir, ROOT)?;
    if phase == "prefix" {
        fs::create_dir_all(root.parent().ok_or("no Sim sandbox")?)?;
        fs::create_dir(&root)?;
    }
    let root = root.canonicalize()?;
    if !root.starts_with(world_dir.canonicalize()?) {
        return Err("restart path escaped the sandbox".into());
    }
    static LAB: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    let lab = LAB
        .get_or_init(|| crate::m0_reads::lab_binary(repo))
        .clone()?;
    let binary = match binary {
        Some(path) => path.to_owned(),
        None => cached_fdcare_bin(repo)?,
    };
    Run {
        control: Control {
            path: root.join("wp13"),
            trial: &trial,
        },
        lab,
        binary,
        root,
        registries: repo.join("registries").canonicalize()?,
    }
    .phase(phase)
}

pub(super) fn execute(
    args: &[String],
    repo: &Path,
    world_dir: &Path,
    world: &str,
    seed: u64,
    binary: Option<&Path>,
) -> (i32, String, String) {
    let [phase] = args else {
        return (
            2,
            String::new(),
            "expected one fixed restart phase\n".into(),
        );
    };
    if world != SANDBOX || seed != SEED || !phases().any(|p| p == phase) {
        return (
            2,
            String::new(),
            "requires the sealed register-restart-m0 Sim script and its public seed\n".into(),
        );
    }
    run(phase, repo, world_dir, binary)
        .unwrap_or_else(|err| catalog_refusal_json(526, &err.to_string(), &[]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_evidence_requires_the_observed_native_count_even_for_zero() {
        let stats = parse_json(r#"{"republished":0,"text":"0","negative":-1,"total":27}"#).unwrap();
        assert_eq!(observed(&stats, "republished", 0).unwrap(), 0);
        assert_eq!(observed(&stats, "total", 27).unwrap(), 27);
        for key in ["missing", "text", "negative", "total"] {
            assert!(observed(&stats, key, 0).is_err(), "accepted {key}");
        }
    }

    #[test]
    fn restart_rejects_other_worlds_seeds_and_free_form_arguments_before_io() {
        let unused = Path::new("no-restart-files");
        let run = |world: &str, seed: u64, phase: &str| {
            execute_wp13_subcommand_in_sandbox(
                &[SCRIPT.into(), phase.into()],
                unused,
                unused,
                world,
                seed,
                None,
            )
        };
        let (exit, raw, _) = run("real:test", SEED, "prefix");
        assert_eq!(exit, 7);
        assert_eq!(
            json_str(&parse_json(&raw).unwrap(), "refusal_code"),
            Some("FDCARE-REF-325")
        );
        for (world, seed, phase) in [
            ("shadow:test", SEED, "prefix"),
            (SANDBOX, SEED + 1, "prefix"),
            (SANDBOX, SEED, "../unknown"),
        ] {
            assert_eq!(run(world, seed, phase).0, 2);
        }
        assert_eq!(execute(&[], unused, unused, SANDBOX, SEED, None).0, 2);
    }

    #[test]
    fn source_and_script_bind_every_proposal_to_the_fixed_sim_history() {
        let script = script();
        assert_eq!(script.seed, 185);
        assert_eq!(script.world_id, SANDBOX);
        assert_eq!(script.steps.len(), 12);
        let t = Trial::new().unwrap();
        assert!(t.expected(0).is_err());
        assert!(t.events.projected(4).is_err());
        assert_ne!(input_id(&t.events.prefix), input_id(&t.events.settle));
        assert_ne!(input_id(&t.events.settle), input_id(&t.events.recovery));
        assert_eq!(source().len(), 64);
        for step in script.steps {
            assert_eq!(step.argv, ["xtask", "wp13-m0", SCRIPT, step.name.as_str()]);
            assert_eq!(
                step.expect.exit,
                expected_failure(&step.name).map_or(0, |(_, exit)| i32::from(exit))
            );
        }
    }
}
