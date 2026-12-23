//! `e2e:m0-reads-core` phases and steps for the BD-058 reference reads (plan §7–§12).
//!
//! The real `fdcare` binary runs `refclass list`, `units cards`, `units dialect show`, `calendar
//! show --mmwr|--source|--site`, `clock explain` and `verify <bundle>` in the shared `sim:W-reads`
//! sandbox, through [`crate::m0_reads::invoke`] (same environment and trace log as the ledger
//! reads). Unknown ids refuse 346 with the nearest match and a spring-gap stamp refuses 109.
//!
//! `bundle-seed` builds a fresh `FMT-EVIDBUNDLE-1` bundle from this tree with `xtask::evidence`
//! (the format's registered decoder accepts it before it is written) and lays it out under
//! `m0-reads/bundle/` with a copy of every file it lists, so the filed `evidence/M0.toml` is never
//! touched. `bundle-verify` checks it offline; `bundle-tampered` changes one byte of one listed
//! file and expects 235; `bundle-unknown` names a missing bundle and expects the nearest one.

use std::fs;
use std::io::Write as _;
use std::path::Path;

use fdcare_core::ids::Digest32;

use crate::e2e::{Expect, JsonValue, PathPat, RefusalCode, Step, format_json};

/// The bundle root inside the sandbox; `fdcare` runs with the sandbox root as working directory.
const BUNDLE_ROOT: &str = "m0-reads/bundle";
const BUNDLE: &str = "m0-reads/bundle/evidence/M0.toml";
/// The same tree with one more line in its plan file, bundled again.
const SECOND_ROOT: &str = "m0-reads/bundle-2";
const SECOND_BUNDLE: &str = "m0-reads/bundle-2/evidence/M0.toml";
const MISSING_BUNDLE: &str = "m0-reads/bundle/evidence/M1.toml";
const WAITING: &str = "US-TX-WAITING-2026-SYNTH";
const HOLDING: &str = "US-TX-HOLDING-2026-ASSUMED";
/// Custody or death at 22:00 CST the evening before the 2026 spring change (plan §8.5 fixture).
const FROM: &str = "2026-03-07T22:00";

/// `argv` (without `--json`) of the `fdcare` call a reference phase makes.
fn fdcare_argv(phase: &str) -> Option<Vec<String>> {
    let argv: Vec<&str> = match phase {
        "refclass-list" => vec!["refclass", "list"],
        "units-cards" => vec!["units", "cards"],
        "units-card" => vec!["units", "cards", "--card", "CONST-FT-TO-M"],
        "units-card-unknown" => vec!["units", "cards", "--card", "CONST-FT-TO-MM"],
        "units-dialect" => vec!["units", "dialect", "show", "1.02"],
        "units-dialect-final" => vec!["units", "dialect", "show", "1.01"],
        "units-dialect-unknown" => vec!["units", "dialect", "show", "1.02x"],
        "calendar-mmwr" => vec!["calendar", "show", "--mmwr"],
        "calendar-source" => vec!["calendar", "show", "--source", "1.02"],
        "calendar-site" => vec!["calendar", "show", "--site", "America/Chicago"],
        "calendar-site-unknown" => vec!["calendar", "show", "--site", "America/Chicgo"],
        "clock-waiting" => vec!["clock", "explain", WAITING, "--from", FROM],
        "clock-holding" => vec!["clock", "explain", HOLDING, "--from", FROM],
        "clock-gap" => vec!["clock", "explain", HOLDING, "--from", "2026-03-08T02:30"],
        "clock-unknown-rule" => vec!["clock", "explain", "US-TX-WAITING-2026-SYNT", "--from", FROM],
        "bundle-verify" | "bundle-tampered" => vec!["verify", BUNDLE],
        "bundle-verify-second" => vec!["verify", SECOND_BUNDLE],
        "bundle-unknown" => vec!["verify", MISSING_BUNDLE],
        _ => return None,
    };
    Some(argv.into_iter().map(str::to_owned).collect())
}

/// Whether `phase` is one of this module's phases.
#[must_use]
pub fn handles(phase: &str) -> bool {
    matches!(phase, "bundle-seed" | "refclass-inputs") || fdcare_argv(phase).is_some()
}

/// Run one reference phase in the sandbox rooted at `root`.
pub fn run(
    root: &Path,
    repo_root: &Path,
    phase: &str,
    fdcare_bin: Option<&Path>,
) -> Result<(i32, String, String), String> {
    if phase == "bundle-seed" {
        return seed_bundle(root, repo_root).map(|out| (0, out, String::new()));
    }
    if phase == "refclass-inputs" {
        return check_list(root, repo_root).map(|out| (0, out, String::new()));
    }
    let argv = fdcare_argv(phase).ok_or_else(|| format!("unknown reference phase {phase}"))?;
    let binary = fdcare_bin.ok_or("the real fdcare binary is required (FDCARE_BIN)")?;
    if phase == "bundle-tampered" {
        change_one_listed_byte(root)?;
    }
    let response = crate::m0_reads::invoke(root, binary, &argv)?;
    if phase == "refclass-list" && response.0 == 0 {
        fs::File::create_new(root.join(LIST_OUTPUT))
            .and_then(|mut out| out.write_all(response.1.as_bytes()))
            .map_err(|e| e.to_string())?;
    }
    Ok(response)
}

const LIST_OUTPUT: &str = "m0-reads/refclass-list.json";
const LIST_GOLDEN: &str = "crates/fdcare-cli/tests/goldens/envelopes/refclass_list.golden.json";
const EXPECTED_LIST: &[u8] =
    include_bytes!("../../crates/fdcare-cli/tests/goldens/envelopes/refclass_list.golden.json");
const READ_INPUTS: &[(&str, &[u8])] = &[
    (
        "registries/verbs.toml",
        include_bytes!("../../registries/verbs.toml"),
    ),
    (
        "registries/lifts.toml",
        include_bytes!("../../registries/lifts.toml"),
    ),
    (
        "crates/fdcare-claim/src/lift/refclass.rs",
        include_bytes!("../../crates/fdcare-claim/src/lift/refclass.rs"),
    ),
    (
        "crates/fdcare-cli/src/reference_read.rs",
        include_bytes!("../../crates/fdcare-cli/src/reference_read.rs"),
    ),
    (
        "crates/fdcare-cli/src/reference_read/classes.rs",
        include_bytes!("../../crates/fdcare-cli/src/reference_read/classes.rs"),
    ),
];

fn read_revision(inputs: impl Iterator<Item = String>) -> String {
    Digest32::blake3(inputs.collect::<String>().as_bytes()).to_hex()
}

/// Keep the CLI's original sealed envelope intact. Independently read the
/// retained output and this checkout's inputs in a second harness step.
fn check_list(root: &Path, repo: &Path) -> Result<String, String> {
    let hash = |path: &Path| {
        fs::read(path)
            .map(|bytes| Digest32::blake3(&bytes).to_hex())
            .map_err(|e| e.to_string())
    };
    let sources = READ_INPUTS
        .iter()
        .map(|(path, _)| hash(&repo.join(path)))
        .collect::<Result<Vec<_>, _>>()?;
    let absent = match fs::symlink_metadata(repo.join("registries/refclass.toml")) {
        Ok(_) => false,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(error) => return Err(error.to_string()),
    };
    Ok(format_json(&JsonValue::Object(
        [
            ("role".into(), JsonValue::str("internal-read")),
            ("world".into(), JsonValue::str(crate::m0_reads::WORLD)),
            ("registry_absent".into(), JsonValue::Bool(absent)),
            (
                "revision".into(),
                JsonValue::str(read_revision(sources.into_iter())),
            ),
            (
                "expected".into(),
                JsonValue::str(hash(&repo.join(LIST_GOLDEN))?),
            ),
            (
                "observed".into(),
                JsonValue::str(hash(&root.join(LIST_OUTPUT))?),
            ),
        ]
        .into(),
    )))
}

fn list_inputs() -> Expect {
    let expected = Digest32::blake3(EXPECTED_LIST).to_hex();
    let revision = read_revision(
        READ_INPUTS
            .iter()
            .map(|(_, bytes)| Digest32::blake3(bytes).to_hex()),
    );
    let mut check = Expect::ok()
        .with_json_path("/role", JsonValue::str("internal-read"))
        .and_then(|e| e.with_json_path("/world", JsonValue::str("sim:W-reads")))
        .and_then(|e| e.with_json_path("/registry_absent", JsonValue::Bool(true)))
        .and_then(|e| e.with_json_path("/revision", JsonValue::str(revision)))
        .and_then(|e| e.with_json_path("/expected", JsonValue::str(&expected)))
        .and_then(|e| e.with_json_path("/observed", JsonValue::str(&expected)))
        .expect("reference-class evidence paths")
        .with_evidence(PathPat::Exact(LIST_GOLDEN.into()))
        .with_evidence(PathPat::Exact(LIST_OUTPUT.into()));
    for &(path, _) in READ_INPUTS {
        check = check.with_evidence(PathPat::Exact(path.into()));
    }
    check
}

/// Lay out this tree's bundle, then a second one of the same files with a changed plan.
fn seed_bundle(root: &Path, repo_root: &Path) -> Result<String, String> {
    let (first, summary) = lay_out(repo_root, root, BUNDLE_ROOT)?;
    let changed = root.join("m0-reads/bundle-2-source");
    copy_tree(&root.join(BUNDLE_ROOT), &changed)?;
    let plan = changed.join(crate::evidence::PLAN_PART);
    let mut text = fs::read_to_string(&plan).map_err(|e| e.to_string())?;
    text.push('\n');
    fs::write(&plan, text).map_err(|e| e.to_string())?;
    let (second, _) = lay_out(&changed, root, SECOND_ROOT)?;
    if first == second {
        return Err("a changed plan file gave the same evidence bundle".into());
    }
    Ok(summary)
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let next = to.join(entry.file_name());
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_tree(&entry.path(), &next)?;
        } else {
            fs::copy(entry.path(), &next).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Build the bundle of `source`, check it with the registered decoder, and write it under
/// `root/at` with copies of every file it lists. Returns its text and a summary line.
fn lay_out(source: &Path, root: &Path, at: &str) -> Result<(String, String), String> {
    let bundle = crate::evidence::build(source).map_err(|violations| {
        let first = violations
            .first()
            .map_or_else(String::new, |v| format!("{} {}: {}", v.code, v.path, v.detail));
        format!("evidence bundle build failed ({} violations; {first})", violations.len())
    })?;
    let text = crate::evidence::render(&bundle);
    crate::evidence::validate_payload(&text, false)?;
    let base = root.join(at);
    for file in &bundle.files {
        let to = base.join(&file.path);
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        fs::copy(source.join(&file.path), &to).map_err(|e| format!("{}: {e}", file.path))?;
    }
    fs::create_dir_all(base.join("evidence")).map_err(|e| e.to_string())?;
    fs::write(base.join("evidence/M0.toml"), &text).map_err(|e| e.to_string())?;
    let summary = format!(
        "{{\"ok\":true,\"phase\":\"bundle-seed\",\"format\":\"{}\",\"decoder_accepts\":true,\"files\":{},\"scripts\":{}}}\n",
        crate::evidence::FORMAT,
        bundle.files.len(),
        bundle.scripts.len()
    );
    Ok((text, summary))
}

/// Flip the low bit of the first byte of the bundle's plan file copy.
fn change_one_listed_byte(root: &Path) -> Result<(), String> {
    let path = root.join(BUNDLE_ROOT).join(crate::evidence::PLAN_PART);
    let mut bytes = fs::read(&path).map_err(|e| e.to_string())?;
    let first = bytes.first_mut().ok_or("the plan file copy is empty")?;
    *first ^= 1;
    fs::write(&path, bytes).map_err(|e| e.to_string())
}

/// The reference-read steps, run after the ledger reads and before `head-unchanged`.
#[must_use]
pub fn steps() -> Vec<Step> {
    let step = |name: &str, phase: &str, expect: Expect| {
        Step::new(
            name,
            vec!["xtask".into(), "m0-reads-fixture".into(), phase.into()],
            expect,
        )
    };
    let expect = |exit: i32, paths: &[(&str, JsonValue)]| -> Expect {
        paths
            .iter()
            .try_fold(Expect::ok().with_exit(exit), |e, (ptr, v)| {
                e.with_json_path(ptr, v.clone())
            })
            .expect("m0-reads-core reference expectation")
    };
    let refuse = |code: u16, exit: i32, paths: &[(&str, JsonValue)]| -> Expect {
        let mut all = vec![
            ("/exit", JsonValue::Int(exit.into())),
            ("/refusal/code", JsonValue::str(format!("FDCARE-REF-{code:03}"))),
        ];
        all.extend(paths.iter().cloned());
        expect(exit, &all).with_refusal(RefusalCode::from_u16(code))
    };
    let s = JsonValue::str;
    let t = JsonValue::Bool(true);
    vec![
        step(
            "refclass-list",
            "refclass-list",
            expect(
                0,
                &[
                    ("/verb", s("refclass list")),
                    ("/world/instance", s("W-reads")),
                    (
                        "/anchor/heads/0/digest",
                        JsonValue::str(Digest32::blake3(b"").to_hex()),
                    ),
                    ("/data/count", s("0")),
                    ("/data/classes", JsonValue::Array(Vec::new())),
                    ("/data/registry", JsonValue::Null),
                    ("/data/epsilon_admissible", JsonValue::Bool(false)),
                    ("/data/open", s("OPEN-CLAIM-2")),
                    ("/data/open_due", s("M1")),
                    ("/data/open_default", s("No ε form; FlipMargin only")),
                    ("/epistemic/decision_grade", JsonValue::Bool(false)),
                ],
            ),
        ),
        step("refclass-inputs", "refclass-inputs", list_inputs()),
        step(
            "units-cards",
            "units-cards",
            expect(0, &[
                ("/verb", s("units cards")),
                ("/data/count", s("4")),
                ("/data/cards/0/id", s("CONST-FT-TO-M")),
                ("/data/cards/0/factor", s("381/1250")),
                ("/data/cards/2/law", s("Affine")),
                ("/data/cards/3/admitted_for_conversion", t.clone()),
            ]),
        ),
        step(
            "units-card",
            "units-card",
            expect(0, &[
                ("/data/count", s("1")),
                ("/data/cards/0/id", s("CONST-FT-TO-M")),
                ("/data/cards/0/to_unit", s("m")),
            ]),
        ),
        step(
            "unknown-card-346",
            "units-card-unknown",
            refuse(346, 2, &[
                ("/refusal/fix_cmd/verb", s("units cards")),
                ("/refusal/fix_cmd/argv/1", s("CONST-FT-TO-M")),
                ("/data/nearest", s("CONST-FT-TO-M")),
            ]),
        ),
        step(
            "units-dialect-show",
            "units-dialect",
            expect(0, &[
                ("/verb", s("units dialect show")),
                ("/data/source/id", s("1.02")),
                ("/data/lanes/0/lane", s("wonder-provisional-residence")),
                ("/data/lanes/1/lane", s("wonder-provisional-occurrence")),
                ("/data/registered_columns", s("0")),
            ]),
        ),
        step(
            "units-dialect-show-final",
            "units-dialect-final",
            expect(0, &[
                ("/data/source/id", s("1.01")),
                ("/data/lanes/0/lane", s("wonder-final-annual")),
            ]),
        ),
        step(
            "unknown-source-346",
            "units-dialect-unknown",
            refuse(346, 2, &[
                ("/refusal/fix_cmd/verb", s("units dialect show")),
                ("/data/nearest", s("1.02")),
            ]),
        ),
        step(
            "calendar-mmwr",
            "calendar-mmwr",
            expect(0, &[
                ("/verb", s("calendar show")),
                ("/data/calendar", s("mmwr")),
                ("/data/first_year", s("2000")),
                ("/data/last_year", s("2030")),
                ("/data/years/25/year", s("2025")),
                ("/data/years/25/weeks", s("53")),
            ]),
        ),
        step(
            "calendar-source",
            "calendar-source",
            expect(0, &[
                ("/data/calendar", s("source")),
                ("/data/lanes/0/outcome_vintage_rule", s("first provisional release 12 weeks after period end")),
                ("/data/lanes/0/max_age_days", s("45")),
            ]),
        ),
        step(
            "calendar-site",
            "calendar-site",
            expect(0, &[
                ("/data/calendar", s("site")),
                ("/data/year", s("1970")),
                ("/data/transitions/0/kind", s("gap")),
                ("/data/transitions/1/kind", s("fold")),
            ]),
        ),
        step(
            "unknown-site-346",
            "calendar-site-unknown",
            refuse(346, 2, &[
                ("/refusal/fix_cmd/argv/1", s("America/Chicago")),
                ("/data/nearest", s("America/Chicago")),
            ]),
        ),
        step(
            "clock-waiting-elapsed-binds",
            "clock-waiting",
            expect(0, &[
                ("/verb", s("clock explain")),
                ("/data/clock/kind", s("MinimumWait")),
                ("/data/binding/reading", s("Elapsed")),
                ("/data/binding/local", s("2026-03-09T23:00:00-05:00 CDT")),
                ("/data/readings/wall_clock/local", s("2026-03-09T22:00:00-05:00 CDT")),
                ("/data/world_admission", s("Admitted(Synthetic)")),
            ]),
        ),
        step(
            "clock-holding-wall-binds",
            "clock-holding",
            expect(0, &[
                ("/data/clock/kind", s("Limit")),
                ("/data/clock/semantics_status", s("UnreadFailClosed")),
                ("/data/binding/reading", s("WallClock")),
                ("/data/binding/local", s("2026-03-08T22:00:00-05:00 CDT")),
                ("/data/readings/wall_clock_hours", s("23")),
            ]),
        ),
        step(
            "clock-spring-gap-109",
            "clock-gap",
            refuse(109, 3, &[
                ("/refusal/fix_cmd/verb", s("calendar show")),
                ("/refusal/fix_cmd/argv/1", s("America/Chicago")),
            ]),
        ),
        step(
            "unknown-rule-346",
            "clock-unknown-rule",
            refuse(346, 2, &[
                ("/refusal/fix_cmd/argv/0", s(WAITING)),
                ("/data/nearest", s(WAITING)),
            ]),
        ),
        step(
            "bundle-seed",
            "bundle-seed",
            expect(0, &[("/ok", t.clone()), ("/decoder_accepts", t.clone())]),
        ),
        step(
            "verify-bundle",
            "bundle-verify",
            expect(0, &[
                ("/verb", s("verify")),
                ("/data/verified", t.clone()),
                ("/data/format", s("FMT-EVIDBUNDLE-1")),
                ("/data/network", s("none")),
            ]),
        ),
        step(
            "verify-second-bundle",
            "bundle-verify-second",
            expect(0, &[
                ("/data/verified", t),
                ("/data/format", s("FMT-EVIDBUNDLE-1")),
            ]),
        ),
        step(
            "verify-unknown-bundle-346",
            "bundle-unknown",
            refuse(346, 2, &[("/refusal/fix_cmd/argv/0", s(BUNDLE))]),
        ),
        step(
            "verify-tampered-byte-235",
            "bundle-tampered",
            refuse(235, 8, &[
                ("/data/path", s(crate::evidence::PLAN_PART)),
                ("/refusal/fix_cmd/verb", s("why")),
            ]),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_phase_is_a_reference_phase_and_names_are_unique() {
        let steps = steps();
        let mut names = std::collections::BTreeSet::new();
        for step in &steps {
            assert!(names.insert(step.name.clone()), "duplicate step {}", step.name);
            assert!(handles(&step.argv[2]), "{} has no phase", step.name);
        }
        assert!(!handles("seed"));
        assert!(!handles("head-after"));
        assert_eq!(fdcare_argv("bundle-tampered"), fdcare_argv("bundle-verify"));
    }

    #[test]
    fn retained_answer_cannot_be_missing_or_differ_from_the_frozen_read() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let dir = repo.join("target/test-tmp").join(format!(
            "refclass-inputs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(dir.join("m0-reads")).unwrap();
        assert!(check_list(&dir, repo).is_err());
        fs::write(dir.join(LIST_OUTPUT), &EXPECTED_LIST[1..]).unwrap();
        let response = check_list(&dir, repo).unwrap();
        let actual = crate::e2e::parse_json(&response).unwrap();
        let check = list_inputs();
        let mismatches: Vec<_> = check
            .json_paths
            .iter()
            .filter(|(ptr, expected)| ptr.resolve(&actual) != Some(expected))
            .map(|(ptr, _)| ptr.as_str())
            .collect();
        assert_eq!(mismatches, ["/observed"]);
    }

    #[test]
    fn phases_without_a_binary_or_seed_fail_closed() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/test-tmp")
            .join(format!("m0-reads-ref-unit-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert!(run(&dir, &dir, "units-cards", None).unwrap_err().contains("FDCARE_BIN"));
        assert!(run(&dir, &dir, "no-such-phase", None).unwrap_err().contains("unknown"));
        assert!(change_one_listed_byte(&dir).is_err());
    }
}
