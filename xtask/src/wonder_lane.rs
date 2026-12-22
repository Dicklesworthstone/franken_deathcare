//! Offline `e2e:wonder-lane` fixture for `BD-038` (`WONDER county × month TSV lane`).
//!
//! Exercises the real compiled `fdcare-ingest` binary (`wonder-read`, `wonder-snapshot`,
//! `wonder-revisions`) in an isolated sandbox without linking `fdcare-ingest` into the main
//! closure (`INV-CX-1`). Verifies:
//! - `Observed(0)` vs `Suppressed { lo: 0, hi: 9 }` vs `Missing` vs `Withheld` population;
//! - row-permutation digest invariance (`normalized_digest` identical under reordered rows);
//! - residence (`wonder-provisional-residence`) and occurrence (`wonder-provisional-occurrence`)
//!   bases kept strictly as separate lanes (distinct lane names, distinct digests, and cross-basis
//!   revision refusal `FDCARE-REF-101`);
//! - refusal guards: `255` (raw small count `1..=9` and numeric rate leaking suppressed cell),
//!   `252` (missing population vintage), `260` (terms pin drift), `258` (PII in notes), and
//!   `101` (invalid basis);
//! - signed revisions across two captured vintages (`12 -> 11` gives `observed_delta = "-1"`,
//!   suppressed/missing cells stay `protected_or_missing`, newly/no-longer published cells stay
//!   typed, and `witnessed` remains `false`).
//!
//! Note: these are synthetic operator-declared fixtures (`witnessed = false`); live
//! `GATE-TAPE-01 (b)` requires >= 3 real monthly WONDER exports witnessed before cutoff and is
//! never closed with fixtures.

#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;
use std::process::Command;

use fdcare_core::ids::Sha256;

use crate::e2e::run::resolve_or_build_fdcare_ingest_bin;
use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step, parse_json};

const DIR: &str = "wonder-lane";
const COUNTIES: &[u8] = b"01001\n01003\n01005\n01007\n01009\n";
const TERMS: &[u8] = b"Synthetic statistical-use terms for e2e:wonder-lane; not a live capture.";
const TOTAL: &str = "\"Total\"\t\"Synthetic County\"\t\"01001\"\t\t\t12\t100,000\tUnreliable\n";
const JANUARY: &str = "January 15, 2025";

const USAGE: &str = "Usage: xtask wonder-lane-fixture <seed|read-residence|read-occurrence|refuse-255-small-cell|refuse-255-rate-leak|refuse-252-missing-vintage|refuse-260-terms-drift|refuse-258-pii|refuse-101-invalid-basis|refuse-101-other-basis|snapshot-and-revisions>\n";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn row(county: &str, deaths: &str, pop: &str, rate: &str) -> String {
    format!("\tSynthetic County\t{county}\tJanuary\t2025/01\t{deaths}\t{pop}\t{rate}\n")
}

/// An export laid out as the provisional database writes it. The headings and closing notes are the
/// publisher's; every row between them is made up.
fn export(basis: &str, rows: &str, as_of: &str) -> String {
    format!(
        "{}{rows}\"---\"\n\"Dataset: Provisional Mortality Statistics, 2018 through Last Week\"\n\"Query Parameters:\"\n\"Title: monthly pull of {as_of}\"\n\"Group By: {basis} County; Month\"\n\"Show Totals: True\"\n\"Show Zero Values: True\"\n\"Show Suppressed: True\"\n\"Calculate Rates Per: 100,000\"\n\"Rate Options: Default intercensal populations for years 2001-2009 (except Infant Age Groups)\"\n\"---\"\n\"Help: See http://wonder.cdc.gov/wonder/help/mcd-provisional.html for more information.\"\n\"---\"\n\"Query Date: {as_of} 6:43:49 AM\"\n\"---\"\nCaveats:\n\"1. Population and rates are labeled 'Not Applicable' when location of Death's Occurrence, Autopsy, Place of Death, Weekday or\"\n\"Month are grouped by or limited, due to lack of a valid population. More information:\"\n\"http://wonder.cdc.gov/wonder/help/mcd-provisional.html#NotApplicableRates.\"\n\"2. Deaths occurring through January 04, 2025 as of {as_of}.\"\n",
        header(basis)
    )
}

fn header(basis: &str) -> String {
    format!(
        "\"Notes\"\t\"{basis} County\"\t\"{basis} County Code\"\t\"Month\"\t\"Month Code\"\tDeaths\tPopulation\tCrude Rate\n"
    )
}

fn meta_toml(basis: &str, data_vintage: &str, include_pop: bool) -> String {
    let pop_line = if include_pop {
        "pop_vintage = \"synthetic-pop-2024\"\n"
    } else {
        ""
    };
    format!(
        "basis = \"{basis}\"\nedition = \"synthetic-provisional-v1\"\ndata_vintage = \"{data_vintage}\"\n{pop_line}terms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
        Sha256::digest(TERMS),
        Sha256::digest(COUNTIES),
    )
}

fn seed_fixtures(dir: &Path, repo_root: &Path) -> Result<(i32, String, String), String> {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(err)?;
    }
    fs::create_dir_all(dir).map_err(err)?;
    fs::write(dir.join("counties.txt"), COUNTIES).map_err(err)?;
    fs::write(dir.join("terms.txt"), TERMS).map_err(err)?;
    fs::write(dir.join("bad_terms.txt"), b"Drifted terms bytes for refusal 260.").map_err(err)?;
    fs::copy(
        repo_root.join("registries/sources.toml"),
        dir.join("sources.toml"),
    )
    .map_err(err)?;

    fs::write(
        dir.join("meta_res_v1.toml"),
        meta_toml("residence", "2025-01-15", true),
    )
    .map_err(err)?;
    fs::write(
        dir.join("meta_res_v2.toml"),
        meta_toml("residence", "2025-02-15", true),
    )
    .map_err(err)?;
    fs::write(
        dir.join("meta_occ_v1.toml"),
        meta_toml("occurrence", "2025-01-15", true),
    )
    .map_err(err)?;
    fs::write(
        dir.join("meta_no_pop.toml"),
        meta_toml("residence", "2025-01-15", false),
    )
    .map_err(err)?;
    fs::write(
        dir.join("meta_bad_basis.toml"),
        meta_toml("mixed", "2025-01-15", true),
    )
    .map_err(err)?;

    // v1 residence: Observed(12) on 01001, Suppressed{0,9} + Withheld pop on 01003,
    // Observed(0) on 01007, Missing on 01009; 01005 is omitted so v2 exercises NewlyPublished.
    let rows_v1 = [
        row("01001", "12", "100,000", "Unreliable"),
        row("01003", "Suppressed", "Suppressed", "Suppressed"),
        row("01007", "0", "100,000", "0.0"),
        row("01009", "Missing", "Not Applicable", "Not Applicable"),
    ];
    // The database sums each county's months in a `Total` line, which is no month of the county.
    let table_v1 = format!("{}{TOTAL}{}", rows_v1[0], rows_v1[1..].concat());
    let res_v1 = export("Residence", &table_v1, JANUARY);
    let res_v1_perm = export(
        "Residence",
        &format!("{}{}{}{TOTAL}{}", rows_v1[3], rows_v1[1], rows_v1[2], rows_v1[0]),
        JANUARY,
    );
    fs::write(dir.join("res_v1.tsv"), &res_v1).map_err(err)?;
    fs::write(dir.join("res_v1_perm.tsv"), &res_v1_perm).map_err(err)?;

    // v2 residence: 01001 revised 12->11 (ObservedDelta -1), 01003 Suppressed->10 (ProtectedOrMissing),
    // 01005 newly published Observed(0), 01007 omitted (NoLongerPublished), 01009 Missing->14 (ProtectedOrMissing).
    // The file's own title and dates change with every pull; the query does not.
    let res_v2 = export(
        "Residence",
        &[
            row("01001", "11", "100,000", "Unreliable"),
            row("01003", "10", "100,000", "Unreliable"),
            row("01005", "0", "100,000", "0.0"),
            row("01009", "14", "100,000", "Unreliable"),
        ]
        .concat(),
        "February 15, 2025",
    );
    fs::write(dir.join("res_v2.tsv"), &res_v2).map_err(err)?;

    // The same rows by place of death: a file of its own, headed so.
    fs::write(
        dir.join("occ_v1.tsv"),
        export("Occurrence", &table_v1, JANUARY),
    )
    .map_err(err)?;

    // Planted refusal inputs.
    fs::write(
        dir.join("bad_small_cell.tsv"),
        export(
            "Residence",
            &row("01001", "5", "100,000", "Unreliable"),
            JANUARY,
        ),
    )
    .map_err(err)?;
    fs::write(
        dir.join("bad_rate_leak.tsv"),
        export(
            "Residence",
            &row("01001", "Suppressed", "100,000", "7"),
            JANUARY,
        ),
    )
    .map_err(err)?;
    fs::write(
        dir.join("bad_pii.tsv"),
        format!(
            "{}{}---\nNotes: contact 123-45-6789\n",
            header("Residence"),
            row("01001", "12", "100,000", "Unreliable")
        ),
    )
    .map_err(err)?;

    Ok((
        0,
        "{\"ok\":true,\"phase\":\"seed\",\"lanes\":[\"wonder-provisional-residence\",\"wonder-provisional-occurrence\"],\"witnessed\":false}\n"
            .to_owned(),
        String::new(),
    ))
}

fn validate_ingest_bin(bin: &Path) -> Result<std::path::PathBuf, String> {
    let meta = fs::symlink_metadata(bin).map_err(|_| "fdcare-ingest binary path is unreadable")?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("refusing to invoke symlink or non-file fdcare-ingest binary path".into());
    }
    let resolved = bin.canonicalize().map_err(err)?;
    if resolved.file_stem().and_then(|s| s.to_str()) != Some("fdcare-ingest") {
        return Err("refusing to invoke non-fdcare-ingest binary path".into());
    }
    Ok(resolved)
}

pub(crate) fn invoke_ingest(bin: &Path, args: &[&str]) -> Result<(i32, String, String), String> {
    let resolved = validate_ingest_bin(bin)?;
    let out = Command::new(&resolved)
        .env_clear()
        .args(args)
        .output()
        .map_err(err)?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8(out.stdout).map_err(err)?,
        String::from_utf8(out.stderr).map_err(err)?,
    ))
}

fn path_str(p: &Path) -> Result<&str, String> {
    p.to_str().ok_or_else(|| "non-utf8 path".to_owned())
}

fn run_wonder_read(
    bin: &Path,
    dir: &Path,
    config: &str,
    data: &str,
    terms: &str,
) -> Result<(i32, String, String), String> {
    let cfg = dir.join(config);
    let dat = dir.join(data);
    let cnt = dir.join("counties.txt");
    let trm = dir.join(terms);
    invoke_ingest(
        bin,
        &[
            "wonder-read",
            "--config",
            path_str(&cfg)?,
            "--data",
            path_str(&dat)?,
            "--counties",
            path_str(&cnt)?,
            "--terms",
            path_str(&trm)?,
        ],
    )
}

pub(crate) fn json_str<'a>(v: &'a JsonValue, key: &str) -> Option<&'a str> {
    v.as_object().and_then(|o| o.get(key)).and_then(JsonValue::as_str)
}

fn run_read_residence(bin: &Path, dir: &Path) -> Result<(i32, String, String), String> {
    let (c1, o1, e1) = run_wonder_read(bin, dir, "meta_res_v1.toml", "res_v1.tsv", "terms.txt")?;
    if c1 != 0 {
        return Err(format!("wonder-read residence failed ({c1}): {o1} {e1}"));
    }
    let (c2, o2, e2) =
        run_wonder_read(bin, dir, "meta_res_v1.toml", "res_v1_perm.tsv", "terms.txt")?;
    if c2 != 0 {
        return Err(format!("wonder-read permuted failed ({c2}): {o2} {e2}"));
    }
    let lines1: Vec<&str> = o1.lines().collect();
    let lines2: Vec<&str> = o2.lines().collect();
    if lines1.len() != 5 || lines2.len() != 5 {
        return Err(format!(
            "expected 1 header + 4 rows, got {} and {}",
            lines1.len(),
            lines2.len()
        ));
    }
    let hdr1 = parse_json(lines1[0]).map_err(err)?;
    let hdr2 = parse_json(lines2[0]).map_err(err)?;
    let lane = json_str(&hdr1, "lane").unwrap_or("");
    let d1 = json_str(&hdr1, "normalized_digest").unwrap_or("");
    let d2 = json_str(&hdr2, "normalized_digest").unwrap_or("");
    let witnessed = hdr1
        .as_object()
        .and_then(|o| o.get("witnessed"))
        .and_then(JsonValue::as_bool)
        == Some(false);
    let permutation_invariant = !d1.is_empty() && d1 == d2;

    // Verify exact per-row cell typing across all 4 rows (never substring across rows).
    let mut observed_12_ok = false;
    let mut suppressed_0_9_and_withheld_ok = false;
    let mut observed_zero_ok = false;
    let mut missing_ok = false;
    for row_line in &lines1[1..] {
        let rv = parse_json(row_line).map_err(err)?;
        let county = json_str(&rv, "county_fips").unwrap_or("");
        let deaths = rv.as_object().and_then(|o| o.get("deaths"));
        let pop = rv.as_object().and_then(|o| o.get("population"));
        let rate = rv.as_object().and_then(|o| o.get("crude_rate"));
        let d_kind = deaths.and_then(|v| json_str(v, "kind")).unwrap_or("");
        let p_kind = pop.and_then(|v| json_str(v, "kind")).unwrap_or("");
        let r_kind = rate.and_then(|v| json_str(v, "kind")).unwrap_or("");
        match county {
            "01001" => {
                observed_12_ok = d_kind == "observed"
                    && deaths.and_then(|v| json_str(v, "value")) == Some("12")
                    && p_kind == "observed"
                    && r_kind == "unreliable";
            }
            "01003" => {
                suppressed_0_9_and_withheld_ok = d_kind == "suppressed"
                    && deaths.and_then(|v| json_str(v, "lo")) == Some("0")
                    && deaths.and_then(|v| json_str(v, "hi")) == Some("9")
                    && p_kind == "withheld"
                    && r_kind == "suppressed";
            }
            "01007" => {
                observed_zero_ok = d_kind == "observed"
                    && deaths.and_then(|v| json_str(v, "value")) == Some("0")
                    && p_kind == "observed"
                    && pop.and_then(|v| json_str(v, "value")) == Some("100000");
            }
            "01009" => {
                missing_ok = d_kind == "missing"
                    && p_kind == "not-applicable"
                    && r_kind == "not-applicable";
            }
            other => return Err(format!("unexpected county_fips '{other}' in wonder-read")),
        }
    }

    fs::write(dir.join("res_v1_digest.txt"), format!("{d1}\n")).map_err(err)?;

    let ok = lane == "wonder-provisional-residence"
        && witnessed
        && permutation_invariant
        && observed_12_ok
        && observed_zero_ok
        && suppressed_0_9_and_withheld_ok
        && missing_ok;
    let out = format!(
        "{{\"ok\":{ok},\"phase\":\"read-residence\",\"lane\":\"{lane}\",\"permutation_invariant\":{permutation_invariant},\"observed_zero\":{observed_zero_ok},\"suppressed_0_9\":{suppressed_0_9_and_withheld_ok},\"withheld_pop\":{suppressed_0_9_and_withheld_ok},\"missing\":{missing_ok},\"witnessed\":false,\"normalized_digest\":\"{d1}\"}}\n"
    );
    Ok((if ok { 0 } else { 8 }, out, String::new()))
}

fn run_read_occurrence(bin: &Path, dir: &Path) -> Result<(i32, String, String), String> {
    let (code, stdout, stderr) =
        run_wonder_read(bin, dir, "meta_occ_v1.toml", "occ_v1.tsv", "terms.txt")?;
    if code != 0 {
        return Err(format!("wonder-read occurrence failed ({code}): {stdout} {stderr}"));
    }
    let first = stdout.lines().next().ok_or("empty wonder-read output")?;
    let hdr = parse_json(first).map_err(err)?;
    let lane = json_str(&hdr, "lane").unwrap_or("");
    let occ_digest = json_str(&hdr, "normalized_digest").unwrap_or("");
    let res_digest = fs::read_to_string(dir.join("res_v1_digest.txt")).map_err(err)?;
    let separate_from_residence = !occ_digest.is_empty() && occ_digest != res_digest.trim();
    let ok = lane == "wonder-provisional-occurrence" && separate_from_residence;
    let out = format!(
        "{{\"ok\":{ok},\"phase\":\"read-occurrence\",\"lane\":\"{lane}\",\"separate_from_residence\":{separate_from_residence},\"witnessed\":false,\"normalized_digest\":\"{occ_digest}\"}}\n"
    );
    Ok((if ok { 0 } else { 8 }, out, String::new()))
}

pub(crate) fn capture_snapshot(
    bin: &Path,
    dir: &Path,
    config: &str,
    data: &str,
) -> Result<(String, String), String> {
    let store = dir.join("store");
    let src = dir.join("sources.toml");
    let cfg = dir.join(config);
    let dat = dir.join(data);
    let cnt = dir.join("counties.txt");
    let trm = dir.join("terms.txt");
    let (code, stdout, stderr) = invoke_ingest(
        bin,
        &[
            "wonder-snapshot",
            "--root",
            path_str(&store)?,
            "--sources",
            path_str(&src)?,
            "--config",
            path_str(&cfg)?,
            "--data",
            path_str(&dat)?,
            "--counties",
            path_str(&cnt)?,
            "--terms",
            path_str(&trm)?,
            "--terms-confirmed",
            "--pii-stripped",
        ],
    )?;
    if code != 0 {
        return Err(format!("wonder-snapshot {config} failed ({code}): {stdout} {stderr}"));
    }
    // Enforce zero raw county/cell leakage on snapshot stdout.
    if stdout.contains("\"county_fips\"") || stdout.contains("Synthetic County") {
        return Err(format!("wonder-snapshot leaked cell data: {stdout}"));
    }
    let v = parse_json(stdout.trim()).map_err(err)?;
    let manifest = json_str(&v, "manifest_digest")
        .filter(|s| s.len() == 64)
        .ok_or("missing 64-hex manifest_digest")?
        .to_owned();
    let norm = json_str(&v, "normalized_digest")
        .filter(|s| s.len() == 64)
        .ok_or("missing 64-hex normalized_digest")?
        .to_owned();
    let witnessed = v
        .as_object()
        .and_then(|o| o.get("witnessed"))
        .and_then(JsonValue::as_bool);
    if witnessed != Some(false) {
        return Err(format!("wonder-snapshot must report witnessed=false: {stdout}"));
    }
    Ok((manifest, norm))
}

fn run_snapshot_and_revisions(bin: &Path, dir: &Path) -> Result<(i32, String, String), String> {
    let (res1_m, res1_n) = capture_snapshot(bin, dir, "meta_res_v1.toml", "res_v1.tsv")?;
    // Ensure strictly increasing microsecond capture clock between sequential snapshots.
    std::thread::sleep(std::time::Duration::from_millis(2));
    let (res2_m, _res2_n) = capture_snapshot(bin, dir, "meta_res_v2.toml", "res_v2.tsv")?;
    std::thread::sleep(std::time::Duration::from_millis(2));
    let (occ1_m, occ1_n) = capture_snapshot(bin, dir, "meta_occ_v1.toml", "occ_v1.tsv")?;

    let read_res_digest = fs::read_to_string(dir.join("res_v1_digest.txt")).map_err(err)?;
    if res1_n != read_res_digest.trim() {
        return Err(format!(
            "wonder-snapshot normalized_digest ({res1_n}) diverged from wonder-read ({})",
            read_res_digest.trim()
        ));
    }
    if res1_n == occ1_n {
        return Err("residence and occurrence snapshots must not share normalized_digest".into());
    }

    let store = dir.join("store");
    let src = dir.join("sources.toml");
    let (rc_same, out_same, err_same) = invoke_ingest(
        bin,
        &[
            "wonder-revisions",
            "--root",
            path_str(&store)?,
            "--sources",
            path_str(&src)?,
            "--from",
            &res1_m,
            "--to",
            &res2_m,
        ],
    )?;
    if rc_same != 0 {
        return Err(format!(
            "wonder-revisions residence failed ({rc_same}): {out_same} {err_same}"
        ));
    }

    let rev_lines: Vec<&str> = out_same.lines().collect();
    if rev_lines.len() != 6 {
        return Err(format!(
            "expected 1 revision header + 5 rows, got {}",
            rev_lines.len()
        ));
    }
    let rev_hdr = parse_json(rev_lines[0]).map_err(err)?;
    let rev_hdr_ok = rev_hdr
        .as_object()
        .and_then(|o| o.get("witnessed"))
        .and_then(JsonValue::as_bool)
        == Some(false)
        && rev_hdr.as_object().and_then(|o| o.get("row_count")) == Some(&JsonValue::Int(5));

    let mut delta_01001_ok = false;
    let mut protected_01003_ok = false;
    let mut newly_01005_ok = false;
    let mut removed_01007_ok = false;
    let mut protected_01009_ok = false;
    for line in &rev_lines[1..] {
        let v = parse_json(line).map_err(err)?;
        let county = json_str(&v, "county_fips").unwrap_or("");
        let kind = json_str(&v, "kind").unwrap_or("");
        match county {
            "01001" => delta_01001_ok = kind == "observed_delta" && json_str(&v, "delta") == Some("-1"),
            "01003" => protected_01003_ok = kind == "protected_or_missing",
            "01005" => newly_01005_ok = kind == "newly_published",
            "01007" => removed_01007_ok = kind == "no_longer_published",
            "01009" => protected_01009_ok = kind == "protected_or_missing",
            other => return Err(format!("unexpected county_fips '{other}' in wonder-revisions")),
        }
    }

    // Cross-basis revision (residence -> occurrence) MUST refuse 101 (BasisMismatch, exit 3).
    let (rc_cross, out_cross, _err_cross) = invoke_ingest(
        bin,
        &[
            "wonder-revisions",
            "--root",
            path_str(&store)?,
            "--sources",
            path_str(&src)?,
            "--from",
            &res1_m,
            "--to",
            &occ1_m,
        ],
    )?;
    let cross_v = parse_json(out_cross.trim()).map_err(err)?;
    let cross_code = json_str(&cross_v, "refusal_code").unwrap_or("");
    let cross_basis_refused_101 = rc_cross == 3 && cross_code == "FDCARE-REF-101";

    let ok = rev_hdr_ok
        && delta_01001_ok
        && protected_01003_ok
        && newly_01005_ok
        && removed_01007_ok
        && protected_01009_ok
        && cross_basis_refused_101;
    let out = format!(
        "{{\"ok\":{ok},\"phase\":\"snapshot-and-revisions\",\"observed_delta_neg1\":{delta_01001_ok},\"suppressed_protected\":{protected_01003_ok},\"missing_protected\":{protected_01009_ok},\"newly_published\":{newly_01005_ok},\"no_longer_published\":{removed_01007_ok},\"cross_basis_refused_101\":{cross_basis_refused_101},\"witnessed\":false}}\n"
    );
    Ok((if ok { 0 } else { 8 }, out, String::new()))
}

/// CLI entrypoint for `xtask wonder-lane-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-tmp/wonder-lane"));
    execute_in_sandbox(args, &world_dir, repo_root)
}

/// Sandbox entrypoint invoked by `xtask e2e` (`e2e:wonder-lane`).
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    sandbox_root: &Path,
    repo_root: &Path,
) -> (i32, String, String) {
    let Some(phase) = args.first().map(String::as_str) else {
        return (2, String::new(), USAGE.to_owned());
    };
    if args.len() > 1 {
        return (2, String::new(), USAGE.to_owned());
    }
    let dir = sandbox_root.join(DIR);
    if phase == "seed" {
        return match seed_fixtures(&dir, repo_root) {
            Ok(t) => t,
            Err(e) => (5, String::new(), format!("{e}\n")),
        };
    }

    let bin = match resolve_or_build_fdcare_ingest_bin(repo_root) {
        Ok(b) => b,
        Err(e) => return (5, String::new(), format!("resolve fdcare-ingest: {e}\n")),
    };

    let res = match phase {
        "read-residence" => run_read_residence(&bin, &dir),
        "read-occurrence" => run_read_occurrence(&bin, &dir),
        "refuse-255-small-cell" => {
            run_wonder_read(&bin, &dir, "meta_res_v1.toml", "bad_small_cell.tsv", "terms.txt")
        }
        "refuse-255-rate-leak" => {
            run_wonder_read(&bin, &dir, "meta_res_v1.toml", "bad_rate_leak.tsv", "terms.txt")
        }
        "refuse-252-missing-vintage" => {
            run_wonder_read(&bin, &dir, "meta_no_pop.toml", "res_v1.tsv", "terms.txt")
        }
        "refuse-260-terms-drift" => {
            run_wonder_read(&bin, &dir, "meta_res_v1.toml", "res_v1.tsv", "bad_terms.txt")
        }
        "refuse-258-pii" => {
            run_wonder_read(&bin, &dir, "meta_res_v1.toml", "bad_pii.tsv", "terms.txt")
        }
        "refuse-101-invalid-basis" => {
            run_wonder_read(&bin, &dir, "meta_bad_basis.toml", "res_v1.tsv", "terms.txt")
        }
        "refuse-101-other-basis" => {
            run_wonder_read(&bin, &dir, "meta_occ_v1.toml", "res_v1.tsv", "terms.txt")
        }
        "snapshot-and-revisions" => run_snapshot_and_revisions(&bin, &dir),
        other => {
            return (
                2,
                String::new(),
                format!("FDCARE-REF-346: unknown phase '{other}'\n{USAGE}"),
            );
        }
    };
    match res {
        Ok(triple) => triple,
        Err(e) => (5, String::new(), format!("{e}\n")),
    }
}

fn expect_paths(base: Expect, checks: &[(&str, JsonValue)]) -> Expect {
    checks.iter().fold(base, |acc, (ptr, val)| {
        acc.with_json_path(ptr, val.clone())
            .expect("valid json pointer")
    })
}

/// Build the registered `e2e:wonder-lane` script (`BD-038`).
#[must_use]
pub fn e2e_script() -> Script {
    let step = |name: &str, phase: &str, expect: Expect| {
        Step::new(
            name,
            vec![
                "xtask".to_owned(),
                "wonder-lane-fixture".to_owned(),
                phase.to_owned(),
            ],
            expect,
        )
    };
    let s = |v: &str| JsonValue::str(v);
    let t = JsonValue::Bool(true);
    let f = JsonValue::Bool(false);

    Script {
        name: "wonder-lane".to_owned(),
        description: "BD-038 WONDER county x month TSV lane end-to-end: Observed(0) vs Suppressed{0,9} vs Missing vs Withheld, row-permutation digest invariance, residence vs occurrence separate lanes, refusals 255/252/260/258/101, and signed revisions".to_owned(),
        world_id: "sim-wonder-lane-001".to_owned(),
        seed: 38,
        steps: vec![
            step(
                "wonder-lane-seed",
                "seed",
                expect_paths(Expect::ok(), &[("/ok", t.clone()), ("/witnessed", f.clone())]),
            ),
            step(
                "wonder-lane-read-residence-and-permutation-invariance",
                "read-residence",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/ok", t.clone()),
                        ("/lane", s("wonder-provisional-residence")),
                        ("/permutation_invariant", t.clone()),
                        ("/observed_zero", t.clone()),
                        ("/suppressed_0_9", t.clone()),
                        ("/withheld_pop", t.clone()),
                        ("/missing", t.clone()),
                        ("/witnessed", f.clone()),
                    ],
                ),
            ),
            step(
                "wonder-lane-read-occurrence-separate",
                "read-occurrence",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/ok", t.clone()),
                        ("/lane", s("wonder-provisional-occurrence")),
                        ("/separate_from_residence", t.clone()),
                        ("/witnessed", f.clone()),
                    ],
                ),
            ),
            step(
                "wonder-lane-refuse-255-small-cell",
                "refuse-255-small-cell",
                expect_paths(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(255)),
                    &[("/refusal_code", s("FDCARE-REF-255"))],
                ),
            ),
            step(
                "wonder-lane-refuse-255-rate-leak",
                "refuse-255-rate-leak",
                expect_paths(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(255)),
                    &[("/refusal_code", s("FDCARE-REF-255"))],
                ),
            ),
            step(
                "wonder-lane-refuse-252-missing-vintage",
                "refuse-252-missing-vintage",
                expect_paths(
                    Expect::ok().with_exit(3).with_refusal(RefusalCode::from_u16(252)),
                    &[("/refusal_code", s("FDCARE-REF-252"))],
                ),
            ),
            step(
                "wonder-lane-refuse-260-terms-drift",
                "refuse-260-terms-drift",
                expect_paths(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(260)),
                    &[("/refusal_code", s("FDCARE-REF-260"))],
                ),
            ),
            step(
                "wonder-lane-refuse-258-pii",
                "refuse-258-pii",
                expect_paths(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(258)),
                    &[("/refusal_code", s("FDCARE-REF-258"))],
                ),
            ),
            step(
                "wonder-lane-refuse-101-invalid-basis",
                "refuse-101-invalid-basis",
                expect_paths(
                    Expect::ok().with_exit(3).with_refusal(RefusalCode::from_u16(101)),
                    &[("/refusal_code", s("FDCARE-REF-101"))],
                ),
            ),
            step(
                "wonder-lane-refuse-101-other-basis",
                "refuse-101-other-basis",
                expect_paths(
                    Expect::ok().with_exit(3).with_refusal(RefusalCode::from_u16(101)),
                    &[("/refusal_code", s("FDCARE-REF-101"))],
                ),
            ),
            step(
                "wonder-lane-snapshot-and-revisions",
                "snapshot-and-revisions",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/ok", t.clone()),
                        ("/observed_delta_neg1", t.clone()),
                        ("/suppressed_protected", t.clone()),
                        ("/missing_protected", t.clone()),
                        ("/newly_published", t.clone()),
                        ("/no_longer_published", t.clone()),
                        ("/cross_basis_refused_101", t),
                        ("/witnessed", f),
                    ],
                ),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}
