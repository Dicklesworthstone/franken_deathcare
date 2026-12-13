//! Composed WP-37 M0 end-to-end execution driver (`fdc-program-upi.1.94`, `e2e:wp-37-m0`,
//! plan §29.12, §34.3, §39.1–§39.2).
//!
//! Composes the two WP-37 M0 beads in the isolated `xtask e2e` Sim sandbox (`FDCARE_WORLD_DIR`),
//! read-only against the live tree; every artifact and every negative lives under `wp37/`:
//!
//! - **`bd221-docschema` (BD-221, `GATE-DOCSCHEMA-01`):** the `docschema` check of the live tree:
//!   every registered region (the `KernelCtl` structs, their doctest example, the kernels table)
//!   equals the body regenerated from its source, in its plan part and in the plan of record;
//!   regeneration is idempotent; the handoff records each region's digest and each source's BLAKE3.
//! - **`bd227-evidence-bundle` (BD-227, `audit:evidence-bundle-m0`):** builds the M0
//!   `FMT-EVIDBUNDLE-1` bundle from this tree twice (byte-identical renders), reads it back with
//!   the frozen reader, checks the claim map (one entry per §39.2 criterion; a met claim cites
//!   listed evidence, an open one names what is missing) and that BD-221's region sources are
//!   listed as schema files with the digests BD-221 recorded, then lays the bundle out in
//!   `wp37/bundle/` with a copy of every listed file and verifies it there offline with the
//!   `xtask` decoder. The filed `evidence/M0.toml` must parse under the frozen reader; whether it
//!   equals this tree's rebuild is reported, not asserted (it is refreshed when gate records land).
//! - **`bd227-fdcare-verify` (BD-227):** the compiled `fdcare verify` checks the sandbox bundle
//!   offline and must report BD-227's meta digest and file count.
//!
//! Negative steps work on copies under `wp37/neg/<case>/` whose pristine state passes the same
//! checker first: hand edits of the generated struct, example and table regions, of the plan of
//! record, and a source edit without regeneration fail `docschema`, naming file, line and region;
//! a changed byte in a listed region source refuses `235` and a withheld gate record `232`
//! (compiled `fdcare verify`, with the `xtask` decoder naming the same file); a restamped claim
//! map with banned wording fails the no-claim lexicon (`490`), and one with an overstated status
//! fails as stale against the rebuild.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::Digest32;
use fdcare_core::refusal::{ActiveRefusalEntry, RefusalCatalog, RefusalCode};
use fdcare_core::rights::VerificationStatus;

use crate::docschema::{self, Kind, REGIONS};
use crate::e2e::log::{JsonValue, parse_json};
use crate::evidence::{self, BUNDLE_PATH, Bundle};
use crate::wp02::{
    finish, is_real_world_id, jbool, jget, jint, jobj_strs, jstr, output_target, parse_flag, q,
    q_arr, q_obj, read_handoff, real_world_refusal, resolve_sandbox_rel, write_artifact,
};

/// Default pinned Sim world id for `e2e:wp-37-m0`.
pub const WP37_DEFAULT_WORLD_ID: &str = "sim-wp37-m0-001";

/// Default pinned Sim seed for `e2e:wp-37-m0`.
pub const WP37_DEFAULT_SEED: u64 = 37;

const BD221_OUT: &str = "wp37/bd221-docschema.json";
const BD227_OUT: &str = "wp37/bd227-evidence-bundle.json";
const VERIFY_OUT: &str = "wp37/bd227-fdcare-verify.json";
/// The sandbox root the bundle is laid out under (`<root>/evidence/M0.toml` plus every listed file).
const BUNDLE_ROOT: &str = "wp37/bundle";
/// The Sim world `fdcare verify` binds (a `ledger`-cluster read needs a bound world).
const VERIFY_WORLD: &str = "sim:W-wp37";
const CATALOG: &str = "wp37/world-catalog.toml";
/// `SOURCE_DATE_EPOCH` the e2e harness gives direct `fdcare` steps.
const EPOCH: &str = "1795996800";
/// The plan part holding every registered region.
const P2: &str = "planning/plan_parts/P2.md";
/// Edit anchors, each occurring once in [`P2`] inside its region (pinned by a unit test).
const STRUCT_ANCHOR: &str = "    pub budget: WorkBudget,\n";
const EXAMPLE_ANCHOR: &str = "WorkBudget::new(1_000)";
const TABLE_ANCHOR: &str = "| kernel-det-l02 | DeterministicPerIsa |";
/// The kernels-registry row the source-edit negative changes without regenerating.
const SOURCE_ANCHOR: &str = "id = \"kernel-det-l02\"\nclass = \"DeterministicPerIsa\"";

/// Usage string for `xtask wp37-m0`.
#[must_use]
pub fn wp37_usage() -> &'static str {
    "Usage: xtask wp37-m0 <step> [flags]\n\
     Steps:\n\
       bd221-docschema [--out <rel>] [--omit-output]\n\
       bd227-evidence-bundle --docschema <rel> [--out <rel>] [--omit-output]\n\
       bd227-fdcare-verify --bundle <rel> [--out <rel>] [--omit-output]\n\
       neg-docschema-struct | neg-docschema-example | neg-docschema-table | neg-docschema-plan |\n\
       neg-docschema-source | neg-235-region-source | neg-232-record-withheld |\n\
       neg-490-claim-wording | neg-claim-map-restamped | gate-bound-precision <case>"
}

// ============================================================================
// CLI entry points (`xtask wp37-m0 <step> ...`)
// ============================================================================

/// Execute `xtask wp37-m0 <step> ...` reading the sandbox env vars (`FDCARE_WORLD_DIR`,
/// `FDCARE_WORLD_ID`, `FDCARE_SEED`; `FDCARE_BIN` is read when the binary is resolved).
#[must_use]
pub fn execute_wp37_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/.wp37-standalone"));
    let world_id = std::env::var("FDCARE_WORLD_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| WP37_DEFAULT_WORLD_ID.to_owned());
    let seed = std::env::var("FDCARE_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(WP37_DEFAULT_SEED);
    execute_wp37_subcommand_in_sandbox(args, repo_root, &world_dir, &world_id, seed, None)
}

/// Execute `xtask wp37-m0 <step> ...` against an explicit sandbox directory, world id and seed.
#[must_use]
pub fn execute_wp37_subcommand_in_sandbox(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    _seed: u64,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let Some(step) = args.first().map(String::as_str) else {
        return (2, String::new(), format!("{}\n", wp37_usage()));
    };
    if matches!(step, "-h" | "--help" | "help") {
        return (0, format!("{}\n", wp37_usage()), String::new());
    }
    let rest = &args[1..];
    let world = parse_flag(rest, "--world").unwrap_or_else(|| world_id.to_owned());
    if is_real_world_id(&world) {
        return real_world_refusal(&world);
    }
    let with_bin = |f: &dyn Fn(&Path) -> (i32, String, String)| {
        let resolved = match fdcare_bin.filter(|p| p.is_file()) {
            Some(p) => Ok(p.to_path_buf()),
            None => crate::refusals::resolve_or_build_fdcare_bin(repo_root),
        };
        match resolved {
            Ok(bin) => f(&bin),
            Err(e) => (
                5,
                String::new(),
                format!("resolve the fdcare binary: {e}\n"),
            ),
        }
    };
    let part = |case, anchor, to, expect: &[(&str, &str, &str)]| {
        neg_docschema(repo_root, world_dir, case, P2, anchor, to, expect)
    };
    match step {
        "gate-bound-precision" => {
            let [case] = rest else { return (2, String::new(), wp37_usage().into()) };
            if !evidence::bounds::PROBES.iter().any(|p|p.0==case) {
                return (2, String::new(), wp37_usage().into());
            }
            let probe = || -> Result<String,String> {
                let root = neg_root(world_dir, &format!("gate-bound-{case}"))?;
                let (bundle, text) = build_bundle(repo_root)?;
                lay_out(repo_root, &root, &bundle, &text)?;
                evidence::bounds::probe(&root, case)
            };
            match probe() {
                Ok(out) => (0, out, String::new()),
                Err(err) => (1, String::new(), format!("{err}\n")),
            }
        }
        "bd221-docschema" => step_bd221(rest, repo_root, world_dir),
        "bd227-evidence-bundle" => step_bd227(rest, repo_root, world_dir),
        "bd227-fdcare-verify" => with_bin(&|bin| step_fdcare_verify(rest, world_dir, bin)),
        "neg-docschema-struct" => part(
            "struct-hand-edit",
            STRUCT_ANCHOR,
            "    pub budget: u64,\n",
            &[("drift", P2, "kernelctl-struct")],
        ),
        "neg-docschema-example" => part(
            "example-hand-edit",
            EXAMPLE_ANCHOR,
            "WorkBudget::new(2_000)",
            &[("drift", P2, "kernelctl-example")],
        ),
        "neg-docschema-table" => part(
            "table-hand-edit",
            TABLE_ANCHOR,
            "| kernel-det-l02 | Exact |",
            &[("drift", P2, "kernels-table")],
        ),
        "neg-docschema-plan" => neg_docschema(
            repo_root,
            world_dir,
            "plan-of-record-hand-edit",
            docschema::PLAN_PATH,
            STRUCT_ANCHOR,
            "    pub budget: u64,\n",
            &[("plan_stale", docschema::PLAN_PATH, "kernelctl-struct")],
        ),
        "neg-docschema-source" => neg_docschema(
            repo_root,
            world_dir,
            "source-edit-not-regenerated",
            "registries/kernels.toml",
            SOURCE_ANCHOR,
            "id = \"kernel-det-l02\"\nclass = \"Exact\"",
            &[
                ("drift", P2, "kernels-table"),
                ("plan_stale", docschema::PLAN_PATH, "kernels-table"),
            ],
        ),
        "neg-235-region-source" | "neg-232-record-withheld" => {
            with_bin(&|bin| neg_bundle_bytes(step, repo_root, world_dir, bin))
        }
        "neg-490-claim-wording" => neg_claim_map(repo_root, world_dir, true),
        "neg-claim-map-restamped" => neg_claim_map(repo_root, world_dir, false),
        other => (
            2,
            String::new(),
            format!("unknown `xtask wp37-m0` step '{other}'\n{}\n", wp37_usage()),
        ),
    }
}

// ============================================================================
// BD-221: generated plan regions equal their sources (`GATE-DOCSCHEMA-01`)
// ============================================================================

fn kind_str(kind: Kind) -> &'static str {
    match kind {
        Kind::Struct => "struct",
        Kind::Table => "table",
        Kind::Example => "example",
    }
}

fn b3(bytes: &[u8]) -> String {
    Digest32::blake3(bytes).to_hex()
}

fn step_bd221(args: &[String], repo_root: &Path, world_dir: &Path) -> (i32, String, String) {
    let (out_rel, out_path, omit) = match output_target(args, world_dir, BD221_OUT) {
        Ok(t) => t,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };
    let report = docschema::check(repo_root);
    if !report.violations.is_empty() {
        let lines: Vec<String> = report.violations.iter().map(ToString::to_string).collect();
        return (
            1,
            String::new(),
            format!("BD-221 docschema failed:\n{}\n", lines.join("\n")),
        );
    }
    let all_current = report.regions.len() == REGIONS.len()
        && report
            .regions
            .iter()
            .all(|(_, _, d, part, plan)| d.len() == 64 && *part && *plan);
    let kinds: BTreeSet<&str> = report.regions.iter().map(|r| kind_str(r.1)).collect();
    if !all_current || kinds.len() != 3 {
        return (
            1,
            String::new(),
            format!("BD-221: regions not all current: {:?}\n", report.regions),
        );
    }
    // Regeneration is idempotent: each body renders identically twice, to the digest checked.
    for (spec, (id, _, digest, _, _)) in REGIONS.iter().zip(&report.regions) {
        match (
            docschema::render(spec, repo_root),
            docschema::render(spec, repo_root),
        ) {
            (Ok(a), Ok(b)) if a == b && b3(a.as_bytes()) == *digest && spec.id == id.as_str() => {}
            _ => {
                return (
                    1,
                    String::new(),
                    format!("BD-221: region {id} does not regenerate to its checked digest\n"),
                );
            }
        }
    }
    let mut sources = Vec::new();
    for src in REGIONS.iter().map(|s| s.source).collect::<BTreeSet<_>>() {
        match fs::read(repo_root.join(src)) {
            Ok(bytes) => sources.push((src.to_owned(), b3(&bytes))),
            Err(e) => {
                return (
                    5,
                    String::new(),
                    format!("BD-221: read {src}: {}\n", e.kind()),
                );
            }
        }
    }
    let digests: Vec<(String, String)> = report
        .regions
        .iter()
        .map(|r| (r.0.clone(), r.2.clone()))
        .collect();
    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-221\",\"gate\":{},\"violations\":0,\"regions\":{},\"region_ids\":{},\"kinds\":{},\"parts_scanned\":{},\"part_current\":{},\"plan_current\":{},\"render_idempotent\":{},\"region_digests\":{},\"sources\":{},\"handoff_path\":{}}}\n",
        q(docschema::GATE_ID),
        report.regions.len(),
        q_arr(report.regions.iter().map(|r| r.0.as_str())),
        q_arr(kinds.iter().copied()),
        report.parts_scanned,
        report.regions.iter().filter(|r| r.3).count(),
        report.regions.iter().filter(|r| r.4).count(),
        report.regions.len(),
        q_obj(&digests),
        q_obj(&sources),
        q(&out_rel),
    );
    finish(payload, &out_path, omit)
}

// ============================================================================
// BD-227: the M0 evidence bundle, rebuilt, read back and verified offline in the sandbox
// ============================================================================

fn violations_text(vs: &[evidence::Violation]) -> String {
    vs.iter()
        .map(|v| format!("{} {}: {}", v.code, v.path, v.detail))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Build this tree's bundle twice (the renders must be byte-identical) and read it back with
/// the frozen reader.
fn build_bundle(repo_root: &Path) -> Result<(Bundle, String), String> {
    let first = evidence::build(repo_root)
        .map_err(|vs| format!("bundle build failed:\n{}", violations_text(&vs)))?;
    let second = evidence::build(repo_root)
        .map_err(|vs| format!("bundle rebuild failed:\n{}", violations_text(&vs)))?;
    let text = evidence::render(&first);
    if evidence::render(&second) != text {
        return Err("two builds of the same tree render different bundles".into());
    }
    evidence::validate_payload(&text, false)
        .map_err(|e| format!("the frozen reader rejects the rebuild: {e}"))?;
    Ok((first, text))
}

/// Lay `text` out at `<base>/evidence/M0.toml` with a copy of every file `bundle` lists.
fn lay_out(repo_root: &Path, base: &Path, bundle: &Bundle, text: &str) -> Result<(), String> {
    for file in &bundle.files {
        copy_rel(repo_root, base, &file.path)?;
    }
    fs::create_dir_all(base.join("gate_records"))
        .map_err(|e| format!("create gate_records: {}", e.kind()))?;
    fs::create_dir_all(base.join("evidence"))
        .map_err(|e| format!("create evidence: {}", e.kind()))?;
    fs::write(base.join(BUNDLE_PATH), text)
        .map_err(|e| format!("write {BUNDLE_PATH}: {}", e.kind()))
}

fn step_bd227(args: &[String], repo_root: &Path, world_dir: &Path) -> (i32, String, String) {
    let (out_rel, out_path, omit) = match output_target(args, world_dir, BD227_OUT) {
        Ok(t) => t,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };
    let bd221 = match read_handoff(args, "--docschema", world_dir, "BD-227", "BD-221") {
        Ok(v) => v,
        Err(e) => return (3, String::new(), e),
    };
    let Some(sources) = jobj_strs(&bd221, &["sources"]).filter(|s| !s.is_empty()) else {
        return (
            3,
            String::new(),
            "BD-227: the BD-221 handoff lists no region sources\n".into(),
        );
    };
    let (bundle, text) = match build_bundle(repo_root) {
        Ok(b) => b,
        Err(e) => return (1, String::new(), format!("BD-227: {e}\n")),
    };
    // The claim map: one entry per §39.2 criterion; a met claim carries a status and cites listed
    // evidence, an open one names what is missing.
    let listed: BTreeSet<&str> = bundle.files.iter().map(|f| f.blake3.as_str()).collect();
    let mut problems = Vec::new();
    if bundle.claims.len() != evidence::CLAIM_RULES.len() {
        problems.push(format!(
            "{} criteria, the claim rules cover {}",
            bundle.claims.len(),
            evidence::CLAIM_RULES.len()
        ));
    }
    for c in &bundle.claims {
        if let Some(d) = c.evidence.iter().find(|d| !listed.contains(d.as_str())) {
            problems.push(format!("{} cites {d}, which no [[file]] lists", c.id));
        }
        match c.status {
            Some(_) if c.evidence.is_empty() || !c.missing.is_empty() => problems.push(format!(
                "met {} cites no evidence or still names something missing",
                c.id
            )),
            None if c.missing.is_empty() => {
                problems.push(format!("open {} names nothing missing", c.id));
            }
            _ => {}
        }
    }
    // BD-221's region sources are listed as schema files with the digests BD-221 recorded.
    for (path, digest) in &sources {
        match bundle.files.iter().find(|f| f.path == *path) {
            Some(f) if f.kind == "schema" && f.blake3 == *digest => {}
            Some(f) => problems.push(format!(
                "{path} is listed as {} {}; BD-221 recorded {digest}",
                f.kind, f.blake3
            )),
            None => problems.push(format!("{path} (a BD-221 region source) is not listed")),
        }
    }
    if !problems.is_empty() {
        return (
            1,
            String::new(),
            format!("BD-227 claim map:\n{}\n", problems.join("\n")),
        );
    }
    // Lay the bundle out in the sandbox and verify it there offline with the registered decoder.
    let base = match resolve_sandbox_rel(world_dir, BUNDLE_ROOT) {
        Ok(b) => b,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };
    if let Err(e) = lay_out(repo_root, &base, &bundle, &text) {
        return (5, String::new(), format!("BD-227 layout: {e}\n"));
    }
    let report = evidence::verify(&base, BUNDLE_PATH);
    if !report.violations.is_empty() {
        return (
            1,
            String::new(),
            format!(
                "BD-227 sandbox verify:\n{}\n",
                violations_text(&report.violations)
            ),
        );
    }
    let verified = report.files.iter().filter(|f| f.3).count();
    // The filed bundle must parse under the frozen reader; its freshness is reported only.
    let filed = match fs::read_to_string(repo_root.join(BUNDLE_PATH)) {
        Ok(t) => t,
        Err(e) => {
            return (
                5,
                String::new(),
                format!("BD-227: read {BUNDLE_PATH}: {}\n", e.kind()),
            );
        }
    };
    if let Err(e) = evidence::validate_payload(&filed, false) {
        return (
            1,
            String::new(),
            format!("BD-227: the frozen reader rejects {BUNDLE_PATH}: {e}\n"),
        );
    }
    let by_kind: Vec<(String, String)> = ["environment", "plan", "record", "schema", "source"]
        .iter()
        .map(|k| {
            let n = bundle.files.iter().filter(|f| f.kind == *k).count();
            ((*k).to_owned(), n.to_string())
        })
        .collect();
    let met = bundle.claims.iter().filter(|c| c.status.is_some()).count();
    let open: Vec<&str> = bundle
        .claims
        .iter()
        .filter(|c| c.status.is_none())
        .map(|c| c.id.as_str())
        .collect();
    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-227\",\"audit\":{},\"format\":{},\"meta_digest\":{},\"render_identical\":true,\"reader_accepts\":true,\"files\":{},\"files_by_kind\":{},\"files_verified\":{verified},\"scripts\":{},\"criteria\":{},\"claims_met\":{met},\"open\":{},\"exit_ready\":{},\"region_sources_listed\":{},\"sandbox_violations\":0,\"bundle\":{},\"filed_reader_accepts\":true,\"filed_equals_rebuild\":{},\"handoff_path\":{}}}\n",
        q(evidence::AUDIT_ID),
        q(evidence::FORMAT),
        q(&report.digest),
        bundle.files.len(),
        q_obj(&by_kind),
        report.scripts,
        bundle.claims.len(),
        q_arr(open.iter().copied()),
        open.is_empty(),
        sources.len(),
        q(&format!("{BUNDLE_ROOT}/{BUNDLE_PATH}")),
        filed == text,
        q(&out_rel),
    );
    finish(payload, &out_path, omit)
}

// ============================================================================
// BD-227: the compiled `fdcare verify` reads the sandbox bundle offline
// ============================================================================

/// Run `fdcare verify <bundle_rel> --json` with the sandbox root as working directory, bound to
/// the one-world Sim catalog [`CATALOG`] and nothing else from the environment.
fn fdcare_verify(
    bin: &Path,
    world_dir: &Path,
    bundle_rel: &str,
) -> Result<(i32, JsonValue), String> {
    let catalog = resolve_sandbox_rel(world_dir, CATALOG)?;
    let text = format!(
        "schema = \"fdcare.world_catalog/1\"\n\n[[world]]\nid = \"{VERIFY_WORLD}\"\ndata_hash = \"{}\"\n",
        b3(VERIFY_WORLD.as_bytes())
    );
    write_artifact(&catalog, text.as_bytes())?;
    // `fdcare` runs in `world_dir`, so a sandbox given as a relative path (`e2e --log-dir
    // target/...`) would leave a relative catalog path pointing nowhere from there.
    let catalog = std::path::absolute(&catalog)
        .map_err(|e| format!("cannot resolve {CATALOG}: {}", e.kind()))?;
    let out = Command::new(bin)
        .env_clear()
        .current_dir(world_dir)
        .args(["verify", bundle_rel, "--json"])
        .env("FDCARE_WORLD", VERIFY_WORLD)
        .env("FDCARE_WORLD_CATALOG", &catalog)
        .env("SOURCE_DATE_EPOCH", EPOCH)
        .output()
        .map_err(|e| format!("spawn fdcare verify: {}", e.kind()))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let v = parse_json(stdout.trim()).map_err(|e| {
        format!(
            "fdcare verify printed no envelope ({e}); stderr: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )
    })?;
    Ok((out.status.code().unwrap_or(5), v))
}

/// `", <code>: <what>"` when an `fdcare` envelope carries a refusal, else empty.
fn refusal_note(env: &JsonValue) -> String {
    match (
        jstr(env, &["refusal", "code"]),
        jstr(env, &["refusal", "what"]),
    ) {
        (Some(code), what) => format!(", {code}: {}", what.unwrap_or("")),
        _ => String::new(),
    }
}

fn array_len(v: &JsonValue, path: &[&str]) -> Option<usize> {
    match jget(v, path)? {
        JsonValue::Array(a) => Some(a.len()),
        _ => None,
    }
}

fn step_fdcare_verify(args: &[String], world_dir: &Path, bin: &Path) -> (i32, String, String) {
    let (out_rel, out_path, omit) = match output_target(args, world_dir, VERIFY_OUT) {
        Ok(t) => t,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };
    let bd227 = match read_handoff(args, "--bundle", world_dir, "BD-227 verify", "BD-227") {
        Ok(v) => v,
        Err(e) => return (3, String::new(), e),
    };
    let (Some(rel), Some(digest), Some(files), Some(criteria)) = (
        jstr(&bd227, &["bundle"]),
        jstr(&bd227, &["meta_digest"]),
        jint(&bd227, &["files"]),
        jint(&bd227, &["criteria"]),
    ) else {
        return (
            3,
            String::new(),
            "BD-227 verify: the BD-227 handoff lacks bundle, meta_digest, files or criteria\n"
                .into(),
        );
    };
    let (exit, env) = match fdcare_verify(bin, world_dir, rel) {
        Ok(r) => r,
        Err(e) => return (5, String::new(), format!("BD-227 verify: {e}\n")),
    };
    let files_text = files.to_string();
    let criteria_len = usize::try_from(criteria).ok();
    let checks = [
        ("exit 0", exit == 0),
        ("verb verify", jstr(&env, &["verb"]) == Some("verify")),
        ("verified", jbool(&env, &["data", "verified"]) == Some(true)),
        (
            "format",
            jstr(&env, &["data", "format"]) == Some(evidence::FORMAT),
        ),
        (
            "meta digest equals BD-227's",
            jstr(&env, &["data", "meta_digest"]) == Some(digest),
        ),
        (
            "file count equals BD-227's",
            jstr(&env, &["data", "files_verified"]) == Some(files_text.as_str()),
        ),
        (
            "criteria equal BD-227's",
            array_len(&env, &["data", "criteria"]) == criteria_len,
        ),
        (
            "exit_ready equals BD-227's",
            jbool(&env, &["data", "exit_ready"]) == jbool(&bd227, &["exit_ready"]),
        ),
        ("offline", jstr(&env, &["data", "network"]) == Some("none")),
    ];
    let failed: Vec<&str> = checks.iter().filter(|c| !c.1).map(|c| c.0).collect();
    if !failed.is_empty() {
        return (
            1,
            String::new(),
            format!(
                "BD-227 fdcare verify (exit {exit}{}) disagrees: {}\n",
                refusal_note(&env),
                failed.join(", ")
            ),
        );
    }
    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-227\",\"verb\":\"verify\",\"world\":{},\"bundle\":{},\"verified\":true,\"meta_digest\":{},\"files_verified\":{files},\"criteria\":{criteria},\"network\":\"none\",\"certificates\":{},\"witness_tokens\":{},\"handoff_path\":{}}}\n",
        q(VERIFY_WORLD),
        q(rel),
        q(digest),
        array_len(&env, &["data", "certificates"]).unwrap_or(0),
        array_len(&env, &["data", "witness_tokens"]).unwrap_or(0),
        q(&out_rel),
    );
    finish(payload, &out_path, omit)
}

// ============================================================================
// Negatives: every mutation is applied to a copy under `wp37/neg/<case>/` whose pristine state
// passes the same checker first. The live tree is only read.
// ============================================================================

/// A fresh copy root `wp37/neg/<case>[-n]` inside the sandbox.
fn neg_root(world_dir: &Path, case: &str) -> Result<PathBuf, String> {
    let mut n = 0u32;
    loop {
        let rel = if n == 0 {
            format!("wp37/neg/{case}")
        } else {
            format!("wp37/neg/{case}-{n}")
        };
        let p = resolve_sandbox_rel(world_dir, &rel)?;
        if !p.exists() {
            fs::create_dir_all(&p).map_err(|e| format!("create {rel}: {}", e.kind()))?;
            return Ok(p);
        }
        n += 1;
    }
}

fn copy_rel(repo_root: &Path, dst: &Path, rel: &str) -> Result<(), String> {
    let to = dst.join(rel);
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("create {rel}: {}", e.kind()))?;
    }
    fs::copy(repo_root.join(rel), &to)
        .map(|_| ())
        .map_err(|e| format!("copy {rel}: {}", e.kind()))
}

/// Replace the single occurrence of `from` in `<root>/<rel>` with `to`.
fn replace_once(root: &Path, rel: &str, from: &str, to: &str) -> Result<(), String> {
    let p = root.join(rel);
    let text = fs::read_to_string(&p).map_err(|e| format!("read {rel}: {}", e.kind()))?;
    let n = text.matches(from).count();
    if n != 1 {
        return Err(format!(
            "{rel}: the edit anchor {from:?} occurs {n} times, expected once"
        ));
    }
    fs::write(&p, text.replacen(from, to, 1)).map_err(|e| format!("write {rel}: {}", e.kind()))
}

fn neg_fail(bead: &str, case: &str, msg: &str) -> (i32, String, String) {
    (1, String::new(), format!("{bead} {case}: {msg}\n"))
}

/// The registered region a docschema violation names.
fn violation_region(v: &docschema::Violation) -> String {
    let text = v.to_string();
    REGIONS
        .iter()
        .find(|s| text.contains(&format!("`{}`", s.id)))
        .map_or_else(String::new, |s| s.id.to_owned())
}

/// The catalogue row for `code`, or the step's failure.
fn catalogue_row(
    bead: &str,
    case: &str,
    code: u16,
) -> Result<&'static ActiveRefusalEntry, (i32, String, String)> {
    RefusalCode::new(code)
        .and_then(|c| RefusalCatalog::embedded_m0().get_active(c.as_u16()))
        .ok_or_else(|| {
            neg_fail(
                bead,
                case,
                &format!("FDCARE-REF-{code} is not an active row"),
            )
        })
}

/// BD-221: one edit of a copy (a generated region by hand, the plan of record, or a source
/// without regenerating) fails `docschema` with exactly `expect` as `(code, path, region)`;
/// regenerating the parts from source then repairs every part finding, leaving only the plan of
/// record's (reassembled from the parts by a separate step).
fn neg_docschema(
    repo_root: &Path,
    world_dir: &Path,
    case: &'static str,
    edit_rel: &str,
    from: &str,
    to: &str,
    expect: &[(&str, &str, &str)],
) -> (i32, String, String) {
    let bead = "BD-221";
    let root = match neg_root(world_dir, case) {
        Ok(r) => r,
        Err(e) => return neg_fail(bead, case, &e),
    };
    let mut rels: BTreeSet<&str> = REGIONS.iter().flat_map(|s| [s.part, s.source]).collect();
    rels.insert(docschema::PLAN_PATH);
    for rel in &rels {
        if let Err(e) = copy_rel(repo_root, &root, rel) {
            return neg_fail(bead, case, &e);
        }
    }
    let control = docschema::check(&root);
    if !control.violations.is_empty() {
        let lines: Vec<String> = control.violations.iter().map(ToString::to_string).collect();
        return neg_fail(
            bead,
            case,
            &format!("the pristine copy did not pass: {}", lines.join("; ")),
        );
    }
    if let Err(e) = replace_once(&root, edit_rel, from, to) {
        return neg_fail(bead, case, &e);
    }
    let report = docschema::check(&root);
    if report.violations.is_empty() {
        return neg_fail(bead, case, "the edited copy passed docschema");
    }
    let mut got: Vec<(String, String, String)> = report
        .violations
        .iter()
        .map(|v| {
            (
                v.code().to_owned(),
                v.path().to_owned(),
                violation_region(v),
            )
        })
        .collect();
    got.sort();
    let mut want: Vec<(String, String, String)> = expect
        .iter()
        .map(|(c, p, r)| ((*c).to_owned(), (*p).to_owned(), (*r).to_owned()))
        .collect();
    want.sort();
    if got != want {
        return neg_fail(
            bead,
            case,
            &format!("docschema reported {got:?}, expected {want:?}"),
        );
    }
    let after = match docschema::write(&root) {
        Ok(_) => docschema::check(&root),
        Err(v) => return neg_fail(bead, case, &format!("regeneration refused: {v}")),
    };
    let left: Vec<&str> = after
        .violations
        .iter()
        .map(docschema::Violation::code)
        .collect();
    let plan_findings = want.iter().filter(|w| w.1 == docschema::PLAN_PATH).count();
    if left.len() != plan_findings || left.iter().any(|c| *c != "plan_stale") {
        return neg_fail(
            bead,
            case,
            &format!("after regenerating the parts docschema reports {left:?}"),
        );
    }
    let lines: Vec<String> = report.violations.iter().map(ToString::to_string).collect();
    let line = format!(
        "{{\"ok\":false,\"bead\":{},\"case\":{},\"checker\":\"docschema\",\"gate\":{},\"control_passed\":true,\"exit_code\":1,\"violations\":{},\"codes\":{},\"paths\":{},\"regions\":{},\"parts_repaired_by_regeneration\":true,\"plan_findings_left\":{},\"detail\":{}}}\n",
        q(bead),
        q(case),
        q(docschema::GATE_ID),
        got.len(),
        q_arr(got.iter().map(|g| g.0.as_str())),
        q_arr(got.iter().map(|g| g.1.as_str())),
        q_arr(got.iter().map(|g| g.2.as_str())),
        left.len(),
        q(&lines.join("; ")),
    );
    (1, line, String::new())
}

/// The distinct violation codes the `xtask` decoder reports for the bundle under `root`.
fn decoder_codes(root: &Path) -> Vec<String> {
    let codes: BTreeSet<String> = evidence::verify(root, BUNDLE_PATH)
        .violations
        .iter()
        .map(|v| v.code.to_owned())
        .collect();
    codes.into_iter().collect()
}

/// Lay this tree's bundle out under a fresh `wp37/neg/<case>/` and require the pristine layout to
/// pass the `xtask` decoder and, given a binary, the compiled `fdcare verify`. Returns the copy
/// root, the bundle path relative to the sandbox, and the bundle.
fn pristine_layout(
    repo_root: &Path,
    world_dir: &Path,
    case: &str,
    bin: Option<&Path>,
) -> Result<(PathBuf, String, Bundle), String> {
    let root = neg_root(world_dir, case)?;
    let (bundle, text) = build_bundle(repo_root)?;
    lay_out(repo_root, &root, &bundle, &text)?;
    let codes = decoder_codes(&root);
    if !codes.is_empty() {
        return Err(format!(
            "the pristine layout did not pass the decoder: {codes:?}"
        ));
    }
    let rel_root = root
        .strip_prefix(world_dir)
        .map_err(|_| "the copy root is outside the sandbox".to_owned())?;
    let rel = format!("{}/{BUNDLE_PATH}", rel_root.display());
    if let Some(bin) = bin {
        let (exit, env) = fdcare_verify(bin, world_dir, &rel)?;
        if exit != 0 || jbool(&env, &["data", "verified"]) != Some(true) {
            return Err(format!(
                "the pristine layout did not pass fdcare verify (exit {exit}{})",
                refusal_note(&env)
            ));
        }
    }
    Ok((root, rel, bundle))
}

/// BD-227: one changed byte in a listed BD-221 region source (`235`), or one gate record withheld
/// from the layout (`232`, BD-221's own record when listed). The compiled `fdcare verify` refuses
/// with the catalogue row and names the file; the `xtask` decoder reports the same file and that
/// the bundle no longer matches the copy's rebuild.
fn neg_bundle_bytes(
    step: &str,
    repo_root: &Path,
    world_dir: &Path,
    bin: &Path,
) -> (i32, String, String) {
    let bead = "BD-227";
    let (case, code, decoder) = if step == "neg-235-region-source" {
        ("235-region-source-byte", 235, "evidence.digest_mismatch")
    } else {
        ("232-record-withheld", 232, "evidence.missing_file")
    };
    let row = match catalogue_row(bead, case, code) {
        Ok(r) => r,
        Err(fail) => return fail,
    };
    let (root, rel, bundle) = match pristine_layout(repo_root, world_dir, case, Some(bin)) {
        Ok(t) => t,
        Err(e) => return neg_fail(bead, case, &e),
    };
    let target = if code == 235 {
        // The KernelCtl source BD-221 regenerates its struct and example regions from.
        REGIONS[0].source.to_owned()
    } else {
        let own = format!("gate_records/{}.toml", docschema::GATE_ID);
        let records: Vec<&str> = bundle
            .files
            .iter()
            .filter(|f| f.kind == "record")
            .map(|f| f.path.as_str())
            .collect();
        match records
            .iter()
            .find(|r| **r == own)
            .or_else(|| records.first())
        {
            Some(r) => (*r).to_owned(),
            None => return neg_fail(bead, case, "the bundle lists no gate record"),
        }
    };
    let path = root.join(&target);
    let mutated = if code == 235 {
        fs::read(&path).and_then(|mut bytes| {
            if let Some(last) = bytes.last_mut() {
                *last ^= 1;
            }
            fs::write(&path, bytes)
        })
    } else {
        // Withheld, not deleted: renamed to a dot-name the record listing skips.
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        fs::rename(&path, path.with_file_name(format!(".{name}.withheld")))
    };
    if let Err(e) = mutated {
        return neg_fail(bead, case, &format!("mutate {target}: {}", e.kind()));
    }
    let (exit, env) = match fdcare_verify(bin, world_dir, &rel) {
        Ok(r) => r,
        Err(e) => return neg_fail(bead, case, &e),
    };
    let want = format!("FDCARE-REF-{code}");
    let row_exit = i32::from(row.exit.as_u8());
    let got = jstr(&env, &["refusal", "code"]).unwrap_or("");
    let named = jstr(&env, &["data", "path"]).unwrap_or("");
    if got != want
        || exit != row_exit
        || jstr(&env, &["refusal", "name"]) != Some(row.name.as_str())
        || named != target
    {
        return neg_fail(
            bead,
            case,
            &format!(
                "fdcare verify answered exit {exit} {got} at {named:?}; expected exit {row_exit} {want} at {target:?}"
            ),
        );
    }
    let codes = decoder_codes(&root);
    let mut expected = vec!["bundle.stale".to_owned(), decoder.to_owned()];
    expected.sort();
    if codes != expected {
        return neg_fail(
            bead,
            case,
            &format!("the xtask decoder reported {codes:?}, expected {expected:?}"),
        );
    }
    let line = format!(
        "{{\"ok\":false,\"bead\":{},\"case\":{},\"checker\":\"fdcare verify\",\"control_passed\":true,\"refusal_code\":{},\"refusal_name\":{},\"refusal_family\":{},\"exit_code\":{exit},\"refusal_fix\":{},\"fix_verb\":{},\"path\":{},\"decoder_codes\":{},\"detail\":{}}}\n",
        q(bead),
        q(case),
        q(&want),
        q(&row.name),
        q(&row.family),
        q(&row.fix_hint),
        q(jstr(&env, &["refusal", "fix_cmd", "verb"]).unwrap_or("")),
        q(named),
        q_arr(codes.iter().map(String::as_str)),
        q(jstr(&env, &["refusal", "what"]).unwrap_or("")),
    );
    (exit, line, String::new())
}

/// BD-227: a hand-edited claim map, restamped so its `[meta].digest` is consistent again and the
/// frozen reader alone accepts it. With banned wording in a criterion the decoder reports
/// `claim.wording` (`FDCARE-REF-490`); with an overstated status it reports the bundle stale
/// against the tree's rebuild. Both also differ from the rebuild.
fn neg_claim_map(repo_root: &Path, world_dir: &Path, wording: bool) -> (i32, String, String) {
    let bead = "BD-227";
    let case = if wording {
        "490-banned-criterion-wording"
    } else {
        "claim-map-restamped"
    };
    let (root, _rel, mut bundle) = match pristine_layout(repo_root, world_dir, case, None) {
        Ok(t) => t,
        Err(e) => return neg_fail(bead, case, &e),
    };
    let edited = if wording {
        bundle.claims.first_mut().map(|c| {
            c.criterion.push_str(" The M0 build is compliant.");
            c.id.clone()
        })
    } else {
        bundle
            .claims
            .iter_mut()
            .find(|c| c.status.is_some())
            .map(|c| {
                c.status = Some(match c.status {
                    Some(VerificationStatus::OperationallyObserved) => VerificationStatus::Compiled,
                    _ => VerificationStatus::OperationallyObserved,
                });
                c.id.clone()
            })
    };
    let Some(id) = edited else {
        return neg_fail(bead, case, "the claim map has no entry to edit");
    };
    let text = evidence::render(&bundle);
    if let Err(e) = evidence::validate_payload(&text, false) {
        return neg_fail(
            bead,
            case,
            &format!("the frozen reader rejects the restamped bundle: {e}"),
        );
    }
    if let Err(e) = fs::write(root.join(BUNDLE_PATH), &text) {
        return neg_fail(bead, case, &format!("write {BUNDLE_PATH}: {}", e.kind()));
    }
    let report = evidence::verify(&root, BUNDLE_PATH);
    let codes: BTreeSet<&str> = report.violations.iter().map(|v| v.code).collect();
    let want: BTreeSet<&str> = if wording {
        ["bundle.stale", "claim.wording"].into()
    } else {
        ["bundle.stale"].into()
    };
    if codes != want {
        return neg_fail(
            bead,
            case,
            &format!("the decoder reported {codes:?}, expected {want:?}"),
        );
    }
    let lead_code = if wording {
        "claim.wording"
    } else {
        "bundle.stale"
    };
    let Some(lead) = report.violations.iter().find(|v| v.code == lead_code) else {
        return neg_fail(bead, case, &format!("no {lead_code} finding"));
    };
    if !wording {
        let line = format!(
            "{{\"ok\":false,\"bead\":{},\"case\":{},\"checker\":\"xtask evidence decoder\",\"control_passed\":true,\"edited\":{},\"restamped_reader_accepts\":true,\"exit_code\":1,\"codes\":{},\"path\":{},\"detail\":{}}}\n",
            q(bead),
            q(case),
            q(&id),
            q_arr(codes.iter().copied()),
            q(&lead.path),
            q(&lead.detail),
        );
        return (1, line, String::new());
    }
    if !lead.detail.contains("FDCARE-REF-490")
        || !lead.detail.contains(&id)
        || !lead.detail.contains("compliant")
    {
        return neg_fail(
            bead,
            case,
            &format!(
                "claim.wording does not name 490, {id} and the phrase: {}",
                lead.detail
            ),
        );
    }
    let row = match catalogue_row(bead, case, 490) {
        Ok(r) => r,
        Err(fail) => return fail,
    };
    let exit = i32::from(row.exit.as_u8());
    let line = format!(
        "{{\"ok\":false,\"bead\":{},\"case\":{},\"checker\":\"xtask evidence decoder\",\"control_passed\":true,\"edited\":{},\"restamped_reader_accepts\":true,\"refusal_code\":\"FDCARE-REF-490\",\"refusal_name\":{},\"refusal_family\":{},\"exit_code\":{exit},\"refusal_fix\":{},\"codes\":{},\"detail\":{}}}\n",
        q(bead),
        q(case),
        q(&id),
        q(&row.name),
        q(&row.family),
        q(&row.fix_hint),
        q_arr(codes.iter().copied()),
        q(&lead.detail),
    );
    (exit, line, String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/test-tmp")
            .join(format!("wp37-unit-{tag}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn region_kinds_are_named_and_edit_anchors_occur_once() {
        let kinds: BTreeSet<&str> = REGIONS.iter().map(|s| kind_str(s.kind)).collect();
        assert_eq!(kinds, BTreeSet::from(["example", "struct", "table"]));
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let p2 = fs::read_to_string(root.join(P2)).unwrap();
        for anchor in [STRUCT_ANCHOR, EXAMPLE_ANCHOR, TABLE_ANCHOR] {
            assert_eq!(
                p2.matches(anchor).count(),
                1,
                "{anchor:?} must occur once in {P2}"
            );
        }
        let plan = fs::read_to_string(root.join(docschema::PLAN_PATH)).unwrap();
        assert_eq!(plan.matches(STRUCT_ANCHOR).count(), 1);
        let kernels = fs::read_to_string(root.join("registries/kernels.toml")).unwrap();
        assert_eq!(kernels.matches(SOURCE_ANCHOR).count(), 1);
    }

    #[test]
    fn replace_once_refuses_an_absent_or_repeated_anchor() {
        let dir = scratch("replace");
        fs::write(dir.join("a.md"), "x y x").unwrap();
        assert!(
            replace_once(&dir, "a.md", "x", "z")
                .unwrap_err()
                .contains("2 times")
        );
        assert!(
            replace_once(&dir, "a.md", "q", "z")
                .unwrap_err()
                .contains("0 times")
        );
        replace_once(&dir, "a.md", "y", "z").unwrap();
        assert_eq!(fs::read_to_string(dir.join("a.md")).unwrap(), "x z x");
    }

    #[test]
    fn steps_without_a_handoff_fail_closed_and_real_worlds_refuse() {
        let dir = scratch("handoff");
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let args = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let run = |a: &[&str], world: &str| {
            execute_wp37_subcommand_in_sandbox(
                &args(a),
                &root,
                &dir,
                world,
                WP37_DEFAULT_SEED,
                None,
            )
        };
        let (code, _, err) = run(
            &[
                "bd227-evidence-bundle",
                "--docschema",
                "wp37/absent.json",
                "--omit-output",
            ],
            WP37_DEFAULT_WORLD_ID,
        );
        assert_eq!(code, 3, "{err}");
        assert!(
            !err.contains(&dir.display().to_string()),
            "no absolute path: {err}"
        );
        let (code, out, _) = run(&["bd221-docschema", "--omit-output"], "real-prod-001");
        assert_eq!(code, 7);
        assert!(out.contains("FDCARE-REF-325"));
        assert_eq!(run(&["no-such-step"], WP37_DEFAULT_WORLD_ID).0, 2);
    }
}
