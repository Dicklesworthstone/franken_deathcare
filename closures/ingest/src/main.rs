//! `fdcare-ingest` airlock binary for Day-1 public-data snapshots (`BD-009`, plan §30.6, §32).
//!
//! Subcommands:
//! - `snapshot-live --out <dir> [--sources <registries/sources.toml>]`
//! - `snapshot-fixture --out <dir> [--sources <registries/sources.toml>] [--terms-drift]`
//! - `verify --manifest <path> --store <dir> [--sources <registries/sources.toml>] [--expected-producer <digest>]`
//! - `read --manifest <path> --source <id> [--as-of <YYYY-MM-DD>] [--threshold-days <u32>] [--gate-eligible]`
//! - `check-fault <missing|corrupt|unvintaged|backdated|stale-unflagged|cross-domain-pooled|terms-drift|pii|wonder-no-edition> [--sources <path>] [--scratch <dir>]`
//! - `check-fault tape [--inject <id[,id...]>] [--sources <path>] [--scratch <dir>]` (`BD-037`
//!   `GATE-TAPE-01 (f)` ingest stage, `fdcare_ingest::faults`)
//! - `edgar-read --manifest PATH --data PATH --as-of YYYY-MM-DD` (retained SEC companyconcept USD facts)
//! - `edgar-reproduce --manifest PATH --data PATH --terms PATH --recipe PATH --recipe-digest BLAKE3 --as-of YYYY-MM-DD`
//!   (exact identities from pinned retained filing cells; no capture or witness)
//! - `edgar-retain --root DIR --manifest PATH --data PATH --terms PATH --recipe PATH --recipe-digest BLAKE3 --as-of YYYY-MM-DD`
//!   (retain complete original inputs and the reproduced report under one immutable bundle digest)
//! - `edgar-replay --root DIR --bundle BLAKE3` (replay the original inputs and observation date)
//! - `edgar-rollforward --root DIR --recipe PATH --recipe-digest BLAKE3`
//!   (check exact opening balances, period flows and closing balances from retained cells)
//! - `edgar-corpus --root DIR --recipe PATH --recipe-digest BLAKE3`
//!   (compare a complete pinned expected-cell corpus against retained filing bundles)
//! - `edgar-snapshot --source 7.02|7.03 --data PAGE --terms TERMS --terms-confirmed`
//!   (write the source manifest of a filing page an operator saved by hand; stores nothing)
//! - `edgar-locate --manifest PATH --data PATH --template PATH --template-digest BLAKE3 --filed DATE --as-of DATE [--document-url URL]`
//!   (find a filing's figures by table, row label and column heading, and write the recipe that pins them)
//! - `edgar-mirror --root DIR --recipe PATH --recipe-digest BLAKE3`
//!   (write one `FMT-ISSUER-MIRROR-1` file from every cell of the retained filings a recipe names)
//! - `sqlite-index --db <path>`
//! - `statcan-read --metadata WDS.json --data 13100768.csv --as-of YYYY-MM-DD [--gate-eligible]`
//! - `wonder-read --config METADATA.toml --data EXPORT.tsv --counties FIPS.txt --terms TERMS.txt`
//! - `snapshot --root <abs dir> --config <toml> --data <aggregate.csv> --terms <terms.txt>` (operator aggregate
//!   capture, `fdcare_ingest::snapshot::aggregate`)
//! - `law-snapshot --root DIR --sources REGISTRY --config CONFIG --data TEXT --terms TERMS`
//!   (operator-provided statutory source capture; `BD-047`)

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fdcare_core::rights::vintage::{MAX_CONTENT_BYTES, MAX_TERMS_BYTES};
use fdcare_core::ids::Digest32;
use fdcare_core::time::CivilDate;
use fdcare_ingest::faults::{IngestFault, TapeStageOutcome, run_tape_stage};
use fdcare_ingest::snapshot::{
    CrossingManifest, SnapshotReadOutcome, SnapshotRefusal, SnapshotStore, SourceCatalog, capture,
    generate_format_golden_files, inspect_readonly_sqlite_index, parse_civil_date_iso,
    read_bounded, read_config, read_manifest_with_staleness_check, read_threshold_days,
    run_fault_probe, run_fixture_snapshot_set, run_live_week1_capture,
};

fn parse_flag(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn default_sources_path() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let direct = cwd.join("registries/sources.toml");
    if direct.is_file() {
        return direct;
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(|p| p.join("registries/sources.toml"))
        .unwrap_or(direct)
}

fn resolve_out_dir(raw: Option<String>, fallback_rel: &str) -> PathBuf {
    if let Some(p) = raw {
        let pb = PathBuf::from(&p);
        if pb.is_absolute() {
            return pb;
        }
        if let Some(world_dir) = std::env::var_os("FDCARE_WORLD_DIR").filter(|v| !v.is_empty()) {
            return PathBuf::from(world_dir).join(pb);
        }
        return pb;
    }
    if let Some(world_dir) = std::env::var_os("FDCARE_WORLD_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(world_dir).join(fallback_rel);
    }
    PathBuf::from(fallback_rel)
}

fn resolve_path_arg(raw: &str) -> PathBuf {
    let pb = PathBuf::from(raw);
    if pb.is_absolute() || pb.exists() {
        return pb;
    }
    if let Some(world_dir) = std::env::var_os("FDCARE_WORLD_DIR").filter(|v| !v.is_empty()) {
        let candidate = PathBuf::from(world_dir).join(&pb);
        if candidate.exists() {
            return candidate;
        }
    }
    pb
}

fn normalize_display_path(p: &Path) -> String {
    if let Some(world_dir) = std::env::var_os("FDCARE_WORLD_DIR").filter(|v| !v.is_empty()) {
        let wd = PathBuf::from(world_dir);
        if let Ok(rel) = p.strip_prefix(&wd) {
            return rel.display().to_string();
        }
    }
    p.display().to_string()
}

fn emit_refusal(r: &SnapshotRefusal) -> i32 {
    println!("{}", r.to_json_line());
    eprintln!("{r}");
    r.exit_code
}

/// Pick a fresh scratch directory: `base`, else `base-1`, `base-2`, ... (never reuses one).
fn fresh_scratch(base: &Path, fallback_name: &str) -> PathBuf {
    let mut scratch = base.to_path_buf();
    let mut attempt = 0u32;
    while scratch.exists() {
        attempt = attempt.saturating_add(1);
        scratch = base.with_file_name(format!(
            "{}-{attempt}",
            base.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(fallback_name)
        ));
    }
    scratch
}

/// `check-fault tape [--inject <id[,id...]>] [--sources <path>] [--scratch <dir>]` (`BD-037`).
///
/// Exit `0` when every ingest guard passed (the positive control, or a fault owned by the forecast
/// ledger), the refusal's exit code when a guard refused, `2` on an unknown fault id, and `5` when
/// the stage could not be set up.
fn run_tape_fault_stage(rest: &[String]) -> i32 {
    let mut faults = Vec::new();
    if let Some(list) = parse_flag(rest, "--inject") {
        for id in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let Some(f) = IngestFault::from_id(id) else {
                let known: Vec<&str> = IngestFault::ALL.iter().map(|f| f.id()).collect();
                eprintln!("unknown tape fault '{id}' (known: {})", known.join(", "));
                return 2;
            };
            faults.push(f);
        }
    }
    let sources = parse_flag(rest, "--sources")
        .map(|s| resolve_path_arg(&s))
        .unwrap_or_else(default_sources_path);
    let base = resolve_out_dir(parse_flag(rest, "--scratch"), "tape-fault-scratch");
    let scratch = fresh_scratch(&base, "tape-fault-scratch");
    match run_tape_stage(&faults, &sources, &scratch) {
        Ok(TapeStageOutcome::Passed(report)) => {
            println!("{}", report.to_json_line());
            0
        }
        Ok(TapeStageOutcome::Refused(report)) => {
            println!("{}", report.to_json_line());
            eprintln!("{} [{}]", report.refusal, report.phase.label());
            report.refusal.exit_code
        }
        Err(e) => {
            println!("{}", e.to_json_line(&faults));
            eprintln!("{e}");
            5
        }
    }
}

fn print_usage() {
    eprintln!(
        "Usage: fdcare-ingest <subcommand> [flags]\n\
         Subcommands:\n\
           snapshot-live     --out <dir> [--sources <registries/sources.toml>]\n\
           snapshot-fixture  --out <dir> [--sources <registries/sources.toml>] [--terms-drift]\n\
           verify            --manifest <path> --store <dir> [--sources <registries/sources.toml>] [--expected-producer <digest>]\n\
           read              --manifest <path> --source <id> [--as-of <YYYY-MM-DD>] [--threshold-days <u32>] [--gate-eligible]\n\
           check-fault       <kind> [--sources <path>] [--scratch <dir>]\n\
           check-fault       tape [--inject <id[,id...]>] [--sources <path>] [--scratch <dir>]\n\
           edgar-read        --manifest PATH --data PATH --as-of YYYY-MM-DD\n\
           edgar-reproduce   --manifest PATH --data PATH --terms PATH --recipe PATH --recipe-digest BLAKE3 --as-of YYYY-MM-DD\n\
           edgar-retain      --root DIR --manifest PATH --data PATH --terms PATH --recipe PATH --recipe-digest BLAKE3 --as-of YYYY-MM-DD\n\
           edgar-replay      --root DIR --bundle BLAKE3\n\
           edgar-rollforward --root DIR --recipe PATH --recipe-digest BLAKE3\n\
           edgar-corpus      --root DIR --recipe PATH --recipe-digest BLAKE3\n\
           edgar-snapshot    --source 7.02|7.03 --data PAGE --terms TERMS --terms-confirmed\n\
           edgar-locate      --manifest PATH --data PATH --template PATH --template-digest BLAKE3 --filed DATE --as-of DATE [--document-url URL]\n\
           edgar-mirror      --root DIR --recipe PATH --recipe-digest BLAKE3\n\
           sqlite-index      --db <path>\n\
           statcan-read      --metadata WDS.json --data 13100768.csv --as-of YYYY-MM-DD [--gate-eligible]\n\
           statcan-snapshot  --root DIR --sources REGISTRY --metadata WDS.json --data TABLE.csv --terms TERMS.txt --pop-vintage VINTAGE --terms-confirmed --pii-stripped\n\
           statcan-replay    --root DIR --sources REGISTRY --manifest DIGEST --as-of YYYY-MM-DD [--gate-eligible]\n\
           statcan-revisions --root DIR --sources REGISTRY --from DIGEST --to DIGEST\n\
           wonder-read       --config METADATA.toml --data EXPORT.tsv --counties FIPS.txt --terms TERMS.txt\n\
           wonder-snapshot   --root DIR --sources REGISTRY --config META.toml --data EXPORT.tsv --counties FIPS.txt --terms TERMS.txt --terms-confirmed --pii-stripped\n\
           wonder-revisions  --root DIR --sources REGISTRY --from MANIFEST_B3 --to MANIFEST_B3\n\
           snapshot          --root ABSOLUTE_DIRECTORY --config CONFIG.toml --data AGGREGATES.csv --terms TERMS.txt\n\
           law-snapshot      --root DIR --sources REGISTRY --config CONFIG --data TEXT --terms TERMS\n\
           assetbase         --root STORE --sources REGISTRY --manifests MANIFESTS.jsonl --access ID=STATE[,ID=STATE] --rows ROWS.csv --out ATLAS_ROOT\n\
           assetbase-odbl    --root STORE --sources REGISTRY --manifests MANIFESTS.jsonl --access ID=STATE[,ID=STATE] --rows ROWS.jsonl --core MANIFEST_B3 --core-manifests MANIFESTS.jsonl --core-access ID=STATE[,ID=STATE] --out ATLAS_ROOT"
    );
}

const AGGREGATE_USAGE: &str = "usage: fdcare-ingest snapshot --root ABSOLUTE_DIRECTORY --config CONFIG.toml --data AGGREGATES.csv --terms TERMS.txt";

/// `snapshot`: operator aggregate capture. Exactly one each of `--root`, `--config`, `--data`, `--terms`.
fn run_aggregate_snapshot(rest: &[String]) -> i32 {
    let mut options = BTreeMap::new();
    if rest.len() != 8 {
        eprintln!("{AGGREGATE_USAGE}");
        return 2;
    }
    for pair in rest.as_chunks::<2>().0 {
        if !matches!(
            pair[0].as_str(),
            "--root" | "--config" | "--data" | "--terms"
        ) || options.insert(pair[0].as_str(), pair[1].as_str()).is_some()
        {
            eprintln!("{AGGREGATE_USAGE}");
            return 2;
        }
    }
    let result = (|| {
        let config = read_config(Path::new(options["--config"]))?;
        let content = read_bounded(Path::new(options["--data"]), MAX_CONTENT_BYTES)?;
        let terms = read_bounded(Path::new(options["--terms"]), MAX_TERMS_BYTES)?;
        capture(Path::new(options["--root"]), &config, &content, &terms)
    })();
    match result {
        Ok(receipt) => {
            println!(
                "{{\"manifest_digest\":\"{}\",\"first_manifest_digest\":\"{}\",\"is_first_capture\":{},\"observation_count\":{},\"fetched_micros\":{}}}",
                receipt.manifest_digest.to_hex(),
                receipt.first_manifest_digest.to_hex(),
                receipt.is_first_capture,
                receipt.observation_count,
                receipt.fetched.as_micros()
            );
            0
        }
        Err(error) => {
            eprintln!("{error}");
            i32::from(error.exit_code())
        }
    }
}

/// Reproduce a complete, independently pinned selection before emitting any rows.
/// The offline reader never captures, publishes or witnesses source evidence.
fn run_edgar_reproduce(args: &[String]) -> i32 {
    use fdcare_ingest::edgar::reproduce::{
        MAX_FILING_BYTES, MAX_RECIPE_BYTES, reproduce_filing,
    };
    use fdcare_ingest::edgar::MAX_MANIFEST_BYTES;

    const USAGE: &str = "usage: fdcare-ingest edgar-reproduce --manifest PATH --data PATH --terms PATH --recipe PATH --recipe-digest BLAKE3 --as-of YYYY-MM-DD";
    const FLAGS: [&str; 6] = [
        "--manifest", "--data", "--terms", "--recipe", "--recipe-digest", "--as-of",
    ];
    if matches!(args, [arg] if arg == "--help" || arg == "-h") {
        eprintln!("{USAGE}");
        return 0;
    }
    if args.len() != FLAGS.len() * 2 {
        eprintln!("{USAGE}");
        return 2;
    }
    let mut options = BTreeMap::new();
    for pair in args.as_chunks::<2>().0 {
        if !FLAGS.contains(&pair[0].as_str()) || pair[1].is_empty()
            || pair[1].starts_with("--")
            || options.insert(pair[0].as_str(), pair[1].as_str()).is_some()
        {
            eprintln!("{USAGE}");
            return 2;
        }
    }
    let invalid = |detail| SnapshotRefusal::manifest_corrupt(None, detail);
    let result = (|| {
        let pin = Digest32::from_hex(options["--recipe-digest"])
            .map_err(|_| invalid("recipe digest requires a canonical BLAKE3 digest"))?;
        if pin.to_hex() != options["--recipe-digest"] {
            return Err(invalid("recipe digest requires lowercase hexadecimal"));
        }
        let as_of = parse_civil_date_iso(options["--as-of"], None)?;
        let read = |flag: &str, limit| {
            read_bounded(Path::new(options[flag]), limit)
                .map_err(|_| invalid("cannot read a bounded reproduction input"))
        };
        let manifest = read("--manifest", MAX_MANIFEST_BYTES)?;
        let filing = read("--data", MAX_FILING_BYTES)?;
        let terms = read("--terms", MAX_TERMS_BYTES)?;
        let recipe = read("--recipe", MAX_RECIPE_BYTES)?;
        reproduce_filing(&manifest, &filing, &terms, &recipe, pin, as_of)
    })();
    match result {
        Ok(report) => {
            if std::io::stdout().lock().write_all(report.to_jsonl().as_bytes()).is_err() {
                eprintln!("cannot write reproduction output");
                return 5;
            }
            report.exit_code()
        }
        Err(refusal) => {
            eprintln!("{}", refusal.to_json_line());
            refusal.exit_code
        }
    }
}

/// Required value flags must each occur exactly once, with no extra arguments.
fn edgar_archive_options<'a>(
    args: &'a [String],
    flags: &[&str],
) -> Option<BTreeMap<&'a str, &'a str>> {
    if args.len() != flags.len() * 2 {
        return None;
    }
    let mut options = BTreeMap::new();
    for pair in args.as_chunks::<2>().0 {
        if !flags.contains(&pair[0].as_str()) || pair[1].is_empty()
            || pair[1].starts_with("--")
            || options.insert(pair[0].as_str(), pair[1].as_str()).is_some()
        {
            return None;
        }
    }
    Some(options)
}

fn edgar_archive_digest(raw: &str) -> Result<Digest32, SnapshotRefusal> {
    let pin = Digest32::from_hex(raw).map_err(|_| SnapshotRefusal::manifest_corrupt(
        None, "an archive pin requires a canonical BLAKE3 digest",
    ))?;
    if pin.to_hex() != raw {
        return Err(SnapshotRefusal::manifest_corrupt(
            None, "an archive pin requires lowercase hexadecimal",
        ));
    }
    Ok(pin)
}

fn run_edgar_retain(args: &[String]) -> i32 {
    use fdcare_ingest::edgar::archive::{ReproductionInputs, retain_reproduction};
    use fdcare_ingest::edgar::reproduce::{MAX_FILING_BYTES, MAX_RECIPE_BYTES};
    use fdcare_ingest::edgar::MAX_MANIFEST_BYTES;

    const USAGE: &str = "usage: fdcare-ingest edgar-retain --root DIR --manifest PATH --data PATH --terms PATH --recipe PATH --recipe-digest BLAKE3 --as-of YYYY-MM-DD";
    const FLAGS: [&str; 7] = [
        "--root", "--manifest", "--data", "--terms", "--recipe", "--recipe-digest", "--as-of",
    ];
    if matches!(args, [arg] if arg == "--help" || arg == "-h") {
        eprintln!("{USAGE}");
        return 0;
    }
    let Some(options) = edgar_archive_options(args, &FLAGS) else {
        eprintln!("{USAGE}");
        return 2;
    };
    let result = (|| {
        let expected_recipe_digest = edgar_archive_digest(options["--recipe-digest"])?;
        let as_of = parse_civil_date_iso(options["--as-of"], None)?;
        let read = |flag: &str, limit| read_bounded(Path::new(options[flag]), limit)
            .map_err(|_| SnapshotRefusal::manifest_corrupt(
                None, "cannot read a bounded reproduction input",
            ));
        let manifest = read("--manifest", MAX_MANIFEST_BYTES)?;
        let filing = read("--data", MAX_FILING_BYTES)?;
        let terms = read("--terms", MAX_TERMS_BYTES)?;
        let recipe = read("--recipe", MAX_RECIPE_BYTES)?;
        retain_reproduction(Path::new(options["--root"]), ReproductionInputs {
            manifest: &manifest, filing: &filing, terms: &terms, recipe: &recipe,
            expected_recipe_digest, as_of,
        })
    })();
    match result {
        Ok(receipt) => {
            let line = format!("{}\n", receipt.to_json_line());
            if std::io::stdout().lock().write_all(line.as_bytes()).is_err() {
                eprintln!("cannot write reproduction retention receipt");
                return 5;
            }
            receipt.exit_code
        }
        Err(refusal) => {
            eprintln!("{}", refusal.to_json_line());
            refusal.exit_code
        }
    }
}

fn run_edgar_replay(args: &[String]) -> i32 {
    const USAGE: &str = "usage: fdcare-ingest edgar-replay --root DIR --bundle BLAKE3";
    if matches!(args, [arg] if arg == "--help" || arg == "-h") {
        eprintln!("{USAGE}");
        return 0;
    }
    let Some(options) = edgar_archive_options(args, &["--root", "--bundle"]) else {
        eprintln!("{USAGE}");
        return 2;
    };
    let result = edgar_archive_digest(options["--bundle"]).and_then(|pin| {
        fdcare_ingest::edgar::archive::replay_reproduction(Path::new(options["--root"]), pin)
    });
    match result {
        Ok(report) => {
            if std::io::stdout().lock().write_all(report.to_jsonl().as_bytes()).is_err() {
                eprintln!("cannot write reproduction output");
                return 5;
            }
            report.exit_code()
        }
        Err(refusal) => {
            eprintln!("{}", refusal.to_json_line());
            refusal.exit_code
        }
    }
}

fn run_edgar_rollforward(args: &[String]) -> i32 {
    const USAGE: &str =
        "usage: fdcare-ingest edgar-rollforward --root DIR --recipe PATH --recipe-digest BLAKE3";
    if matches!(args, [arg] if arg == "--help" || arg == "-h") {
        eprintln!("{USAGE}");
        return 0;
    }
    let Some(options) =
        edgar_archive_options(args, &["--root", "--recipe", "--recipe-digest"])
    else {
        eprintln!("{USAGE}");
        return 2;
    };
    let result = (|| {
        let pin = edgar_archive_digest(options["--recipe-digest"])?;
        let recipe = read_bounded(
            Path::new(options["--recipe"]),
            fdcare_ingest::edgar::rollforward::MAX_RECIPE_BYTES,
        )
        .map_err(|_| {
            SnapshotRefusal::manifest_corrupt(None, "cannot read a bounded roll-forward recipe")
        })?;
        fdcare_ingest::edgar::rollforward::reproduce_rollforward(
            Path::new(options["--root"]),
            &recipe,
            pin,
        )
    })();
    match result {
        Ok(report) => {
            let output = report.to_jsonl();
            if std::io::stdout()
                .lock()
                .write_all(output.as_bytes())
                .is_err()
            {
                eprintln!("cannot write roll-forward reproduction output");
                return 5;
            }
            report.exit_code()
        }
        Err(refusal) => {
            eprintln!("{}", refusal.to_json_line());
            refusal.exit_code
        }
    }
}

fn run_edgar_corpus(args: &[String]) -> i32 {
    const USAGE: &str =
        "usage: fdcare-ingest edgar-corpus --root DIR --recipe PATH --recipe-digest BLAKE3";
    if matches!(args, [arg] if arg == "--help" || arg == "-h") {
        eprintln!("{USAGE}");
        return 0;
    }
    let Some(options) =
        edgar_archive_options(args, &["--root", "--recipe", "--recipe-digest"])
    else {
        eprintln!("{USAGE}");
        return 2;
    };
    let result = (|| {
        let pin = edgar_archive_digest(options["--recipe-digest"])?;
        let recipe = read_bounded(
            Path::new(options["--recipe"]),
            fdcare_ingest::edgar::corpus::MAX_RECIPE_BYTES,
        )
        .map_err(|_| {
            SnapshotRefusal::manifest_corrupt(None, "cannot read a bounded corpus recipe")
        })?;
        fdcare_ingest::edgar::corpus::reproduce_corpus(
            Path::new(options["--root"]),
            &recipe,
            pin,
        )
    })();
    match result {
        Ok(report) => {
            let output = report.to_jsonl();
            if std::io::stdout()
                .lock()
                .write_all(output.as_bytes())
                .is_err()
            {
                eprintln!("cannot write corpus reproduction output");
                return 5;
            }
            report.exit_code()
        }
        Err(refusal) => {
            eprintln!("{}", refusal.to_json_line());
            refusal.exit_code
        }
    }
}

/// Write the manifest of a page an operator saved to stdout. The page and its terms stay where they are.
fn run_edgar_snapshot(args: &[String]) -> i32 {
    use fdcare_ingest::edgar::reproduce::{MAX_FILING_BYTES, MAX_TERMS_BYTES};
    use fdcare_ingest::edgar::saved::saved_page;

    const USAGE: &str = "usage: fdcare-ingest edgar-snapshot --source 7.02|7.03 --data PAGE --terms TERMS --terms-confirmed";
    const CONFIRMED: &str = "--terms-confirmed";
    if matches!(args, [arg] if arg == "--help" || arg == "-h") {
        eprintln!("{USAGE}");
        return 0;
    }
    let given: Vec<String> = args.iter().filter(|arg| *arg != CONFIRMED).cloned().collect();
    let options = edgar_archive_options(&given, &["--source", "--data", "--terms"]);
    let (Some(options), 1) = (options, args.len() - given.len()) else {
        eprintln!("{USAGE}");
        return 2;
    };
    let manifest = (|| {
        let read = |flag: &str, limit| read_bounded(Path::new(options[flag]), limit)
            .map_err(|_| SnapshotRefusal::manifest_corrupt(None, "cannot read a bounded filing input"));
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .and_then(|since| i64::try_from(since.as_micros()).ok())
            .ok_or_else(|| SnapshotRefusal::manifest_corrupt(None, "the clock is out of range"))?;
        saved_page(
            options["--source"],
            &read("--data", MAX_FILING_BYTES)?,
            &read("--terms", MAX_TERMS_BYTES)?,
            fdcare_core::time::DcInstant::from_micros(now),
        )
    })();
    match manifest {
        Ok(manifest) => {
            println!("{}", manifest.to_canonical_json());
            0
        }
        Err(refusal) => {
            eprintln!("{}", refusal.to_json_line());
            refusal.exit_code
        }
    }
}

/// Write the recipe to stdout, and to stderr a line for every cell of the template, found or not.
fn run_edgar_locate(args: &[String]) -> i32 {
    use fdcare_ingest::edgar::MAX_MANIFEST_BYTES;
    use fdcare_ingest::edgar::locate::{MAX_TEMPLATE_BYTES, locate_cells};
    use fdcare_ingest::edgar::reproduce::MAX_FILING_BYTES;

    const USAGE: &str = "usage: fdcare-ingest edgar-locate --manifest PATH --data PATH --template PATH --template-digest BLAKE3 --filed YYYY-MM-DD --as-of YYYY-MM-DD [--document-url URL]";
    const FLAGS: [&str; 7] = [
        "--manifest", "--data", "--template", "--template-digest", "--filed", "--as-of",
        "--document-url",
    ];
    if matches!(args, [arg] if arg == "--help" || arg == "-h") {
        eprintln!("{USAGE}");
        return 0;
    }
    let options = edgar_archive_options(args, &FLAGS[..6])
        .or_else(|| edgar_archive_options(args, &FLAGS));
    let Some(options) = options else {
        eprintln!("{USAGE}");
        return 2;
    };
    let located = (|| {
        let read = |flag: &str, limit| read_bounded(Path::new(options[flag]), limit)
            .map_err(|_| SnapshotRefusal::manifest_corrupt(None, "cannot read a bounded filing input"));
        locate_cells(
            &read("--manifest", MAX_MANIFEST_BYTES)?,
            &read("--data", MAX_FILING_BYTES)?,
            &read("--template", MAX_TEMPLATE_BYTES)?,
            edgar_archive_digest(options["--template-digest"])?,
            parse_civil_date_iso(options["--filed"], None)?,
            parse_civil_date_iso(options["--as-of"], None)?,
            options.get("--document-url").copied(),
        )
    })();
    match located {
        Ok(located) => {
            eprint!("{}", located.to_jsonl());
            let Some(recipe) = &located.recipe else {
                let refusal = SnapshotRefusal::manifest_corrupt(
                    None, "no cell of the template is in this filing",
                );
                eprintln!("{}", refusal.to_json_line());
                return refusal.exit_code;
            };
            // The recipe is pinned by its digest, so it is written without a line end of its own.
            if std::io::stdout().lock().write_all(recipe.as_bytes()).is_err() {
                eprintln!("cannot write the reproduction recipe");
                return 5;
            }
            located.exit_code()
        }
        Err(refusal) => {
            eprintln!("{}", refusal.to_json_line());
            refusal.exit_code
        }
    }
}

/// Write the mirror to stdout. Exit 4 means a filing was stale or its own figures disagree.
fn run_edgar_mirror(args: &[String]) -> i32 {
    const USAGE: &str =
        "usage: fdcare-ingest edgar-mirror --root DIR --recipe PATH --recipe-digest BLAKE3";
    if matches!(args, [arg] if arg == "--help" || arg == "-h") {
        eprintln!("{USAGE}");
        return 0;
    }
    let Some(options) = edgar_archive_options(args, &["--root", "--recipe", "--recipe-digest"])
    else {
        eprintln!("{USAGE}");
        return 2;
    };
    let mirror = edgar_archive_digest(options["--recipe-digest"]).and_then(|pin| {
        let recipe = read_bounded(
            Path::new(options["--recipe"]),
            fdcare_ingest::edgar::mirror::MAX_RECIPE_BYTES,
        )
        .map_err(|_| {
            SnapshotRefusal::manifest_corrupt(None, "cannot read a bounded mirror recipe")
        })?;
        fdcare_ingest::edgar::mirror::mirror_filings(Path::new(options["--root"]), &recipe, pin)
    });
    match mirror {
        Ok(mirror) => {
            if std::io::stdout().lock().write_all(&mirror.encode()).is_err() {
                eprintln!("cannot write the issuer mirror");
                return 5;
            }
            if mirror.degraded() { 4 } else { 0 }
        }
        Err(refusal) => {
            eprintln!("{}", refusal.to_json_line());
            refusal.exit_code
        }
    }
}

fn run(args: &[String]) -> i32 {
    let Some(cmd) = args.first().map(String::as_str) else {
        print_usage();
        return 2;
    };
    let rest = &args[1..];
    match cmd {
        "-h" | "--help" | "help" => {
            print_usage();
            0
        }
        "snapshot" => run_aggregate_snapshot(rest),
        "assetbase" => fdcare_ingest::assetbase_cli::run_core_cli(rest),
        "assetbase-odbl" => fdcare_ingest::assetbase_cli::run_odbl_cli(rest),
        "law-snapshot" => fdcare_ingest::law_source::run_cli(rest),
        "edgar-read" => fdcare_ingest::edgar::run_cli(rest),
        "edgar-reproduce" => run_edgar_reproduce(rest),
        "edgar-retain" => run_edgar_retain(rest),
        "edgar-replay" => run_edgar_replay(rest),
        "edgar-corpus" => run_edgar_corpus(rest),
        "edgar-snapshot" => run_edgar_snapshot(rest),
        "edgar-locate" => run_edgar_locate(rest),
        "edgar-mirror" => run_edgar_mirror(rest),
        "edgar-rollforward" => run_edgar_rollforward(rest),
        "statcan-read" => fdcare_ingest::statcan::run_cli(rest),
        "statcan-snapshot" => fdcare_ingest::statcan_capture::run_snapshot_cli(rest),
        "statcan-replay" => fdcare_ingest::statcan_capture::run_replay_cli(rest),
        "statcan-revisions" => fdcare_ingest::statcan_capture::run_revisions_cli(rest),
        "wonder-read" => fdcare_ingest::wonder::run_cli(rest),
        "wonder-snapshot" => fdcare_ingest::mortality_capture::run_wonder_snapshot_cli(rest),
        "wonder-revisions" => fdcare_ingest::mortality_capture::run_wonder_revisions_cli(rest),
        "snapshot-live" => {
            let out_dir = resolve_out_dir(parse_flag(rest, "--out"), "data/snapshots/week1");
            let sources = parse_flag(rest, "--sources")
                .map(|s| resolve_path_arg(&s))
                .unwrap_or_else(default_sources_path);
            match run_live_week1_capture(&out_dir, &sources) {
                Ok((crossing, manifest_path)) => {
                    let captured = crossing
                        .manifests
                        .iter()
                        .filter(|m| !m.capture_status.is_missing())
                        .count();
                    let missing = crossing.manifests.len().saturating_sub(captured);
                    println!(
                        "{{\"ok\":true,\"command\":\"snapshot-live\",\"format\":\"FMT-CROSS-1\",\"manifest_path\":\"{}\",\"crossing_digest\":\"{}\",\"contract_digest\":\"{}\",\"total_lanes\":{},\"captured_lanes\":{},\"missing_lanes\":{}}}",
                        normalize_display_path(&manifest_path),
                        crossing.canonical_digest().to_hex(),
                        crossing.contract.digest().to_hex(),
                        crossing.manifests.len(),
                        captured,
                        missing
                    );
                    0
                }
                Err(r) => emit_refusal(&r),
            }
        }
        "snapshot-fixture" => {
            let out_dir = resolve_out_dir(parse_flag(rest, "--out"), "snapshot-day1");
            let sources = parse_flag(rest, "--sources")
                .map(|s| resolve_path_arg(&s))
                .unwrap_or_else(default_sources_path);
            let terms_drift = has_flag(rest, "--terms-drift");
            match run_fixture_snapshot_set(&out_dir, &sources, terms_drift) {
                Ok((crossing, manifest_path)) => {
                    println!(
                        "{{\"ok\":true,\"command\":\"snapshot-fixture\",\"format\":\"FMT-CROSS-1\",\"manifest_path\":\"{}\",\"crossing_digest\":\"{}\",\"contract_digest\":\"{}\",\"manifest_count\":{}}}",
                        normalize_display_path(&manifest_path),
                        crossing.canonical_digest().to_hex(),
                        crossing.contract.digest().to_hex(),
                        crossing.manifests.len()
                    );
                    0
                }
                Err(r) => emit_refusal(&r),
            }
        }
        "verify" => {
            let Some(manifest_raw) = parse_flag(rest, "--manifest") else {
                eprintln!("missing --manifest <path>");
                return 2;
            };
            let Some(store_raw) = parse_flag(rest, "--store") else {
                eprintln!("missing --store <dir>");
                return 2;
            };
            let manifest_path = resolve_path_arg(&manifest_raw);
            let store_dir = resolve_path_arg(&store_raw);
            let sources = parse_flag(rest, "--sources")
                .map(|s| resolve_path_arg(&s))
                .unwrap_or_else(default_sources_path);
            let catalog = match SourceCatalog::load_from_path(&sources) {
                Ok(c) => c,
                Err(r) => return emit_refusal(&r),
            };
            let store = match SnapshotStore::open(&store_dir) {
                Ok(s) => s,
                Err(r) => return emit_refusal(&r),
            };
            let raw = match fs::read_to_string(&manifest_path) {
                Ok(s) => s,
                Err(e) => {
                    return emit_refusal(&SnapshotRefusal::manifest_corrupt(
                        None,
                        format!("read {}: {e}", manifest_path.display()),
                    ));
                }
            };
            let crossing = match CrossingManifest::from_jsonl(&raw) {
                Ok(c) => c,
                Err(r) => return emit_refusal(&r),
            };
            // Default to this binary's embedded fingerprint. Historical verification requires
            // an explicitly pinned producer supplied independently of the manifest being read.
            let expected_producer = match parse_flag(rest, "--expected-producer") {
                Some(raw) => match fdcare_core::ids::Digest32::from_hex(&raw) {
                    Ok(digest) => digest,
                    Err(_) => {
                        eprintln!("invalid --expected-producer: expected a 64-digit BLAKE3 digest");
                        return 2;
                    }
                },
                None if has_flag(rest, "--expected-producer") => {
                    eprintln!("missing --expected-producer <digest>");
                    return 2;
                }
                None => fdcare_ingest::producer::closure_digest(),
            };
            match store.verify_crossing_from(&crossing, Some(&catalog), expected_producer) {
                Ok(rep) => {
                    println!("{}", rep.to_json_line());
                    0
                }
                Err(r) => emit_refusal(&r),
            }
        }
        "read" => {
            let Some(manifest_raw) = parse_flag(rest, "--manifest") else {
                eprintln!("missing --manifest <path>");
                return 2;
            };
            let Some(source_id) = parse_flag(rest, "--source") else {
                eprintln!("missing --source <id>");
                return 2;
            };
            let manifest_path = resolve_path_arg(&manifest_raw);
            let raw = match fs::read_to_string(&manifest_path) {
                Ok(s) => s,
                Err(e) => {
                    return emit_refusal(&SnapshotRefusal::manifest_corrupt(
                        Some(source_id),
                        format!("read {}: {e}", manifest_path.display()),
                    ));
                }
            };
            let crossing = match CrossingManifest::from_jsonl(&raw) {
                Ok(c) => c,
                Err(r) => return emit_refusal(&r),
            };
            let found =
                match crossing.require_source(&source_id, &manifest_path.display().to_string()) {
                    Ok(found) => found,
                    Err(r) => return emit_refusal(&r),
                };
            let as_of = match parse_flag(rest, "--as-of") {
                Some(s) => match parse_civil_date_iso(&s, Some(&source_id)) {
                    Ok(d) => d,
                    Err(r) => return emit_refusal(&r),
                },
                None => CivilDate::new(2026, 11, 30).expect("valid default date"),
            };
            let threshold = parse_flag(rest, "--threshold-days")
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or_else(|| read_threshold_days(&source_id));
            let gate_eligible = has_flag(rest, "--gate-eligible");
            match read_manifest_with_staleness_check(found, as_of, threshold, gate_eligible) {
                Ok(SnapshotReadOutcome::Fresh { manifest }) => {
                    println!(
                        "{{\"ok\":true,\"command\":\"read\",\"source_id\":\"{}\",\"freshness_state\":\"{}\",\"manifest_digest\":\"{}\"}}",
                        manifest.source_id,
                        manifest.freshness.as_str(),
                        manifest.canonical_digest().to_hex()
                    );
                    0
                }
                Ok(SnapshotReadOutcome::Stale {
                    manifest,
                    silent_days,
                    threshold_days,
                }) => {
                    println!(
                        "{{\"ok\":true,\"command\":\"read\",\"source_id\":\"{}\",\"freshness_state\":\"Stale\",\"silent_days\":{},\"threshold_days\":{},\"manifest_digest\":\"{}\"}}",
                        manifest.source_id,
                        silent_days,
                        threshold_days,
                        manifest.canonical_digest().to_hex()
                    );
                    4
                }
                Err(r) => emit_refusal(&r),
            }
        }
        "check-fault" => {
            let Some(kind) = rest.first().map(String::as_str) else {
                eprintln!("missing fault kind");
                return 2;
            };
            if kind == "tape" {
                return run_tape_fault_stage(rest);
            }
            let sources = parse_flag(rest, "--sources")
                .map(|s| resolve_path_arg(&s))
                .unwrap_or_else(default_sources_path);
            let base_scratch = resolve_out_dir(
                parse_flag(rest, "--scratch"),
                &format!("fault-scratch-{kind}"),
            );
            let scratch = fresh_scratch(&base_scratch, "fault-scratch");
            match run_fault_probe(kind, &sources, &scratch) {
                Ok(()) => {
                    eprintln!("ERROR: fault '{kind}' unexpectedly passed");
                    8
                }
                Err(r) => emit_refusal(&r),
            }
        }
        "dump-format-goldens" => {
            let out_dir = resolve_out_dir(parse_flag(rest, "--out-dir"), "goldens/formats");
            let manifest_path = parse_flag(rest, "--manifest")
                .map(|s| resolve_path_arg(&s))
                .unwrap_or_else(|| PathBuf::from("data/snapshots/week1/week1_manifest.jsonl"));
            let rows_path = parse_flag(rest, "--rows")
                .map(|s| resolve_path_arg(&s))
                .unwrap_or_else(|| PathBuf::from("data/snapshots/week1/week1_rows.jsonl"));
            match generate_format_golden_files(&out_dir, &manifest_path, &rows_path) {
                Ok(s) => {
                    println!(
                        "{{\"ok\":true,\"command\":\"dump-format-goldens\",\"vintage_golden_blake3\":\"{}\",\"vintage_schema_digest\":\"{}\",\"vintage_source_digest\":\"{}\",\"cross_golden_blake3\":\"{}\",\"cross_schema_digest\":\"{}\",\"cross_source_digest\":\"{}\"}}",
                        s.vintage_golden_blake3,
                        s.vintage_schema_digest,
                        s.vintage_source_digest,
                        s.cross_golden_blake3,
                        s.cross_schema_digest,
                        s.cross_source_digest
                    );
                    0
                }
                Err(r) => emit_refusal(&r),
            }
        }
        "sqlite-index" => {
            let Some(db_raw) = parse_flag(rest, "--db") else {
                eprintln!("missing --db <path>");
                return 2;
            };
            let db_path = resolve_path_arg(&db_raw);
            match inspect_readonly_sqlite_index(&db_path) {
                Ok(rep) => {
                    println!(
                        "{{\"ok\":true,\"command\":\"sqlite-index\",\"table_count\":{},\"row_count\":{},\"query_only\":{}}}",
                        rep.table_count, rep.row_count, rep.query_only
                    );
                    0
                }
                Err(r) => emit_refusal(&r),
            }
        }
        other => {
            eprintln!("unknown fdcare-ingest subcommand '{other}'");
            print_usage();
            2
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = run(&args);
    ExitCode::from(u8::try_from(code).unwrap_or(8))
}
