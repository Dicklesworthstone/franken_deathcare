//! `GATE-DATA-02` (plan §32.9): `e2e:cdc-editions` (BD-222).
//!
//! Exports laid out as the provisional database writes them are captured by the compiled
//! `fdcare-ingest`. Each case reads the stored bytes back through the native archive, the edition
//! adapter and the release view, and is compared with a table of deaths and one of exact Poisson
//! limits that share no code with them.
//!
//! Every count is made up. Two things differ from a real monthly export, which prints neither
//! population nor rate for a month: these files print both, because the reliability rules need a
//! rate to act on. A count of 8 is never printed at all, so the case on 8 deaths runs on the rule
//! and on a cell written here.

#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::count::{CountCell, WONDER_SUPPRESSED_HI, WONDER_SUPPRESSED_LO};
use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::{CellKey, RateCell, ReliabilityRule, SourceEditionId};
use fdcare_core::time::CivilDate;
use fdcare_world::demand::release::{
    CheckedCountRelease, CountReleaseHistory, CountReleasePlan, RateWithholding, ReleaseBatch,
    ReleaseCount, ReleaseInputCell, ReleaseRate, ReleaseSupportContext, ReleaseSupportMargin,
    ReleaseViewRow,
};
use fdcare_world::demand::{
    DemandError, EditionCells, MortalityMeasure, NativeWonderArchive, NativeWonderInput,
    NativeWonderSnapshot, ReliabilityState, WonderEdition, WonderEditions, assess_reliability,
    assess_wonder_cell, reliable_from,
};

use crate::demand::{tree_digest, write};
use crate::e2e::run::resolve_or_build_fdcare_ingest_bin;
use crate::e2e::{Expect, JsonValue, Script, Step};
use crate::wonder_lane::capture_snapshot;

const DIR: &str = "cdc-editions";
const SEED: u64 = 222;
const STATE: &str = "01000";
const COUNTIES: &str = "01000\n01001\n01003\n01005\n01007\n01009\n01011\n";
const TERMS: &str = "Synthetic statistical-use terms for e2e:cdc-editions; not a live capture.";
const USAGE: &str = "Usage: xtask cdc-editions-fixture <seed|thresholds|a-correction|b-edition|c-zero|d-infant|e-complement|f-coarser-total|g-floor|neg-narrowed|neg-changed-snapshot|unchanged>\n";

/// `(county, deaths behind the cell in the January export, in the March export)`.
const TRUTH: [(&str, u64, u64); 6] = [
    ("01001", 12, 11),
    ("01003", 4, 5),
    ("01005", 0, 0),
    ("01007", 30, 31),
    ("01009", 10, 9),
    ("01011", 12, 12),
];

/// Exact 95% limits of a Poisson count, from the chi-squared table: `(deaths, lower, upper)`.
const LIMITS: [(u64, f64, f64); 12] = [
    (0, 0.0, 3.689),
    (7, 2.814, 14.423),
    (8, 3.454, 15.763),
    (9, 4.115, 17.085),
    (10, 4.795, 18.390),
    (11, 5.491, 19.682),
    (12, 6.201, 20.962),
    (19, 11.439, 29.671),
    (20, 12.217, 30.888),
    (30, 20.241, 42.827),
    (31, 21.063, 44.002),
    (68, 52.805, 86.206),
];

/// Which edition's rule decides the flags a file prints.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Flags {
    FewerThan20,
    WiderThan160Percent,
}

struct Export {
    name: &'static str,
    vintage: &'static str,
    as_of: &'static str,
    edition: &'static str,
    /// The criterion the query prints for its ages.
    ages: &'static str,
    flags: Flags,
}

const BEFORE: &str = "mcd-provisional-before-2026-02";
const SINCE: &str = "mcd-provisional-since-2026-02";
const INFANTS: &str = "\"Five-Year Age Groups: < 1 year\"\n";
const JANUARY: Export = Export {
    name: "january",
    vintage: "2026-01-10",
    as_of: "January 10, 2026",
    edition: BEFORE,
    ages: "",
    flags: Flags::FewerThan20,
};
const MARCH: Export = Export {
    name: "march",
    vintage: "2026-03-07",
    as_of: "March 07, 2026",
    edition: SINCE,
    ages: "",
    flags: Flags::WiderThan160Percent,
};
/// The infant rule still counts deaths where the general one measures width.
const INFANT: Export = Export {
    name: "infant",
    ages: INFANTS,
    flags: Flags::FewerThan20,
    ..MARCH
};
/// Files whose flags come from the other rule of their own table.
const JANUARY_MISFLAGGED: Export = Export {
    name: "january-misflagged",
    flags: Flags::WiderThan160Percent,
    ..JANUARY
};
const INFANT_MISFLAGGED: Export = Export {
    name: "infant-misflagged",
    flags: Flags::WiderThan160Percent,
    ..INFANT
};
const EXPORTS: [&Export; 5] = [
    &JANUARY,
    &MARCH,
    &INFANT,
    &JANUARY_MISFLAGGED,
    &INFANT_MISFLAGGED,
];

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn limits(deaths: u64) -> Result<(f64, f64), String> {
    LIMITS
        .iter()
        .find(|row| row.0 == deaths)
        .map(|row| (row.1, row.2))
        .ok_or_else(|| format!("no tabulated limits for {deaths} deaths"))
}

/// The deaths, population, rate and limits columns of one place, per 100,000 of `units` such people.
fn columns(deaths: u64, units: u32, flags: Flags) -> Result<String, String> {
    if (1..=9).contains(&deaths) {
        return Ok("Suppressed\t100000\tSuppressed\tSuppressed\tSuppressed".into());
    }
    let (lo, hi) = limits(deaths)?;
    let flagged = match flags {
        Flags::FewerThan20 => deaths < 20,
        Flags::WiderThan160Percent => (hi - lo) * 100.0 > 160.0 * deaths as f64,
    };
    let people = units * 100_000;
    Ok(if flagged && deaths > 0 {
        format!("{deaths}\t{people}\tUnreliable\tUnreliable\tUnreliable")
    } else {
        let per = |value: f64| value / f64::from(units);
        format!(
            "{deaths}\t{people}\t{:.1}\t{:.1}\t{:.1}",
            per(deaths as f64),
            per(lo),
            per(hi)
        )
    })
}

/// One export grouped by state, month and county, with the state's own total for the month.
fn text(export: &Export) -> Result<String, String> {
    let deaths = |row: &(&str, u64, u64)| {
        if export.vintage == JANUARY.vintage {
            row.1
        } else {
            row.2
        }
    };
    let mut out = "\"Notes\"\t\"Residence State\"\t\"Residence State Code\"\t\"Month\"\t\"Month Code\"\t\"Residence County\"\t\"Residence County Code\"\tDeaths\tPopulation\tCrude Rate\tCrude Rate Lower 95% Confidence Interval\tCrude Rate Upper 95% Confidence Interval\n".to_owned();
    for row in &TRUTH {
        writeln!(
            out,
            "\t\"Synthetic State\"\t\"01\"\t\"Jan., 2025\"\t\"2025/01\"\t\"Synthetic County\"\t\"{}\"\t{}",
            row.0,
            columns(deaths(row), 1, export.flags)?
        )
        .map_err(err)?;
    }
    let total = columns(TRUTH.iter().map(deaths).sum(), 6, export.flags)?;
    for month in ["\"Jan., 2025\"\t\"2025/01\"", "\t"] {
        // The database closes with the sum over all months, which is the cell of no month.
        writeln!(
            out,
            "\"Total\"\t\"Synthetic State\"\t\"01\"\t{month}\t\t\t{total}"
        )
        .map_err(err)?;
    }
    write!(
        out,
        "\"---\"\n\"Dataset: Provisional Mortality Statistics, 2018 through Last Week\"\n\"Query Parameters:\"\n\"Title: pull of {as_of}\"\n{}\"Group By: Residence State; Month; Residence County\"\n\"Show Totals: True\"\n\"Show Zero Values: True\"\n\"Show Suppressed: True\"\n\"Calculate Rates Per: 100,000\"\n\"---\"\n\"Help: See http://wonder.cdc.gov/wonder/help/mcd-provisional.html for more information.\"\n\"---\"\n\"Query Date: {as_of} 6:43:49 AM\"\n\"---\"\nCaveats:\n\"1. Deaths occurring through December 27, 2025 as of {as_of}.\"\n",
        export.ages,
        as_of = export.as_of,
    )
    .map_err(err)?;
    Ok(out)
}

/// The publisher dates its new rule to February 2026 and names no day; the first stands in here.
fn editions() -> Result<WonderEditions, String> {
    let edition = |name: &str, year, month, all_age| {
        Ok::<_, String>(WonderEdition {
            id: SourceEditionId::new("1.02", name).map_err(err)?,
            effective_from: CivilDate::new(year, month, 1).map_err(err)?,
            suppressed: (1, 9),
            all_age: Some(all_age),
            infant: Some(ReliabilityRule::MinDeaths(20)),
        })
    };
    WonderEditions::new(vec![
        edition(BEFORE, 2018, 1, ReliabilityRule::MinDeaths(20))?,
        edition(
            SINCE,
            2026,
            2,
            ReliabilityRule::MaxRelativeCiWidth { pct: 160 },
        )?,
    ])
    .map_err(err)
}

fn seed(dir: &Path, repo_root: &Path) -> Result<String, String> {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(err)?;
    }
    let bin = resolve_or_build_fdcare_ingest_bin(repo_root)?;
    let registry = fs::read(repo_root.join("registries/sources.toml")).map_err(err)?;
    for export in EXPORTS {
        let home = dir.join(export.name);
        write(&home.join("counties.txt"), COUNTIES.as_bytes())?;
        write(&home.join("terms.txt"), TERMS.as_bytes())?;
        write(&home.join("sources.toml"), &registry)?;
        write(&home.join("export.tsv"), text(export)?.as_bytes())?;
        let sidecar = format!(
            "basis = \"residence\"\nedition = \"{}\"\ndata_vintage = \"{}\"\npop_vintage = \"synthetic-pop-2025\"\nterms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
            export.edition,
            export.vintage,
            Sha256::digest(TERMS.as_bytes()),
            Sha256::digest(COUNTIES.as_bytes()),
        );
        write(&home.join("sidecar.toml"), sidecar.as_bytes())?;
        let (pin, _) = capture_snapshot(&bin, &home, "sidecar.toml", "export.tsv")?;
        write(&home.join("pin"), pin.as_bytes())?;
    }
    write(&dir.join("stores.txt"), stores(dir)?.as_bytes())?;
    Ok(format!(
        "{{\"ok\":true,\"seed\":{SEED},\"provenance\":\"Sim\",\"captures\":{}}}\n",
        EXPORTS.len()
    ))
}

/// What the producer keeps, less the lock file and working folders.
fn stores(dir: &Path) -> Result<String, String> {
    let mut digests = String::new();
    for export in EXPORTS {
        for part in ["cas", "manifests"] {
            let digest = tree_digest(&dir.join(export.name).join("store").join(part))?;
            writeln!(digests, "{}/{part}\t{digest}", export.name).map_err(err)?;
        }
    }
    Ok(digests)
}

/// One stored capture, read back by the digests of its five inputs.
struct Stored {
    archive: NativeWonderArchive,
    pin: Digest32,
}

impl Stored {
    fn open(dir: &Path, export: &Export) -> Result<Self, String> {
        Self::with(dir, export, |bytes| bytes)
            .and_then(|stored| stored.map_err(|refusal| format!("{}: {refusal}", export.name)))
    }

    /// `change` alters the stored export before the archive sees it.
    fn with(
        dir: &Path,
        export: &Export,
        change: fn(Vec<u8>) -> Vec<u8>,
    ) -> Result<Result<Self, DemandError>, String> {
        let home = dir.join(export.name);
        let store = home.join("store");
        let kept = |file: &str| {
            let hex = Digest32::blake3(&fs::read(home.join(file)).map_err(err)?).to_hex();
            fs::read(store.join("cas/blake3").join(&hex[..2]).join(&hex))
                .map_err(|e| format!("stored {file}: {e}"))
        };
        let pin = fs::read_to_string(home.join("pin")).map_err(err)?;
        let manifest = fs::read(store.join(format!("manifests/1.02/{pin}.jsonl"))).map_err(err)?;
        let pin = Digest32::from_hex(&pin).map_err(err)?;
        let data = change(kept("export.tsv")?);
        let (metadata, counties) = (kept("sidecar.toml")?, kept("counties.txt")?);
        let (terms, registry) = (kept("terms.txt")?, kept("sources.toml")?);
        let mut archive = NativeWonderArchive::new(&registry).map_err(err)?;
        let input = NativeWonderInput {
            manifest: &manifest,
            data: &data,
            metadata: &metadata,
            counties: &counties,
            terms: &terms,
            source_registry: &registry,
        };
        Ok(archive.import(pin, input).map(|pin| Self { archive, pin }))
    }

    fn snapshot(&self) -> Result<&NativeWonderSnapshot, String> {
        self.archive
            .snapshot(self.pin)
            .ok_or_else(|| "an imported capture is gone".to_owned())
    }

    fn read(&self, earlier: Option<&Self>) -> Result<Result<EditionCells, DemandError>, String> {
        let earlier = earlier.map(Self::snapshot).transpose()?;
        Ok(editions()?.read(self.snapshot()?, earlier))
    }
}

fn read(dir: &Path, export: &Export, earlier: Option<&Stored>) -> Result<EditionCells, String> {
    Stored::open(dir, export)?
        .read(earlier)?
        .map_err(|refusal| format!("{}: {refusal}", export.name))
}

fn cell<'a>(read: &'a EditionCells, place: &str) -> Result<&'a ReleaseInputCell, String> {
    read.cells
        .iter()
        .find(|input| input.cell.key.geo == place)
        .ok_or_else(|| format!("no cell for {place}"))
}

fn source_state(read: &EditionCells, place: &str) -> Result<ReliabilityState, String> {
    let input = cell(read, place)?;
    assess_wonder_cell(&input.cell, read.measure, &input.rules)
        .map(|assessed| assessed.tag().source_state)
        .map_err(err)
}

fn count(cell: CountCell) -> String {
    match cell {
        CountCell::Observed(deaths) => format!("Observed({deaths})"),
        CountCell::Suppressed { lo, hi } => format!("Suppressed[{lo},{hi}]"),
        CountCell::MissingShutdown => "Missing".into(),
    }
}

/// The state is the sum of its counties; `mask` names the places the view asks for.
fn plan(read: &EditionCells, mask: &[&str]) -> Result<CountReleaseHistory, String> {
    let key = |place: &str| cell(read, place).map(|input| input.cell.key.clone());
    let keys = |places: &[&str]| places.iter().map(|p| key(p)).collect::<Result<Vec<_>, _>>();
    let counties = keys(&TRUTH.map(|row| row.0))?;
    let universe: Vec<CellKey> = counties.iter().cloned().chain([key(STATE)?]).collect();
    CountReleasePlan::new(
        ReleaseSupportContext {
            source: read.source,
            source_id: "1.02".into(),
            measure: read.measure,
            declaration: declaration(),
        },
        universe,
        vec![ReleaseSupportMargin {
            total: key(STATE)?,
            members: counties,
        }],
        keys(mask)?,
    )
    .map(CountReleaseHistory::new)
    .map_err(err)
}

fn declaration() -> Digest32 {
    Digest32::blake3(b"synthetic state 01 is its six synthetic counties")
}

fn preview(
    history: &CountReleaseHistory,
    read: &EditionCells,
    cells: &[ReleaseInputCell],
) -> Result<CheckedCountRelease, u16> {
    let vintage = cells.first().ok_or(0_u16)?.cell.vintage;
    history
        .preview(ReleaseBatch {
            source: read.source,
            vintage,
            declaration: declaration(),
            cells,
        })
        .map_err(|refusal| refusal.code())
}

/// 0 for a view that is released, or the refusal's number.
fn asked(read: &EditionCells, mask: &[&str]) -> Result<u16, String> {
    Ok(preview(&plan(read, mask)?, read, &read.cells)
        .err()
        .unwrap_or(0))
}

fn row<'a>(view: &'a CheckedCountRelease, place: &str) -> Result<&'a ReleaseViewRow, String> {
    view.rows()
        .iter()
        .find(|row| row.key.geo == place)
        .ok_or_else(|| format!("no row for {place}"))
}

fn view(read: &EditionCells, mask: &[&str]) -> Result<CheckedCountRelease, String> {
    preview(&plan(read, mask)?, read, &read.cells).map_err(|code| format!("view refused {code}"))
}

type Fields = Vec<(&'static str, JsonValue)>;

fn text_value(value: impl std::fmt::Debug) -> JsonValue {
    JsonValue::str(format!("{value:?}"))
}

fn int(value: impl Into<i128>) -> JsonValue {
    JsonValue::Int(value.into())
}

/// Flags for 0, 7, 8, 9, 10, 19 and 20 deaths under each rule and under the program's own floor.
fn thresholds() -> Result<Fields, String> {
    let mut flags = [String::new(), String::new(), String::new()];
    for deaths in [0_u32, 7, 8, 9, 10, 19, 20] {
        let (lo, hi) = limits(deaths.into())?;
        let micros = |value: f64| (value * 1_000_000.0).round() as i64;
        let rate = RateCell::Released {
            value_per_100k_micros: micros(deaths.into()),
            ci95_lo_micros: micros(lo),
            ci95_hi_micros: micros(hi),
        };
        let letter = |state| match state {
            ReliabilityState::Reliable => 'R',
            ReliabilityState::Unreliable => 'U',
            ReliabilityState::NotAssessable => 'n',
        };
        let tag = |rule| {
            let observed = Some(CountCell::Observed(deaths.into()));
            assess_reliability(MortalityMeasure::AllAge, rule, observed, &rate).map_err(err)
        };
        let before = tag(ReliabilityRule::MinDeaths(20))?;
        let since = tag(ReliabilityRule::MaxRelativeCiWidth { pct: 160 })?;
        flags[0].push(letter(before.source_state));
        flags[1].push(letter(since.source_state));
        flags[2].push(letter(since.program_state));
    }
    let from = |rule| int(reliable_from(rule).unwrap_or(0));
    let [before, since, program] = flags.map(|flags| JsonValue::str(&flags));
    Ok(vec![
        ("before", before),
        ("since", since),
        ("program", program),
        ("before_from", from(ReliabilityRule::MinDeaths(20))),
        (
            "since_from",
            from(ReliabilityRule::MaxRelativeCiWidth { pct: 160 }),
        ),
    ])
}

fn correction(dir: &Path) -> Result<Fields, String> {
    let january = Stored::open(dir, &JANUARY)?;
    let march = read(dir, &MARCH, Some(&january))?;
    // Read the earlier capture from its stored bytes again, after the later one.
    let earlier = read(dir, &JANUARY, None)?;
    let (old, new) = (cell(&earlier, "01001")?, cell(&march, "01001")?);
    let hidden = cell(&march, "01009")?;
    Ok(vec![
        ("count", JsonValue::str(count(new.cell.count))),
        ("revision", int(new.cell.revision.unwrap_or(0))),
        ("earlier_count", JsonValue::str(count(old.cell.count))),
        (
            "earlier_vintage_kept",
            JsonValue::Bool(old.cell.vintage == january.pin),
        ),
        ("same_key", JsonValue::Bool(old.cell.key == new.cell.key)),
        // Ten became nine: a signed difference would give the hidden count away.
        (
            "revision_into_suppression",
            JsonValue::Bool(hidden.cell.revision.is_some()),
        ),
    ])
}

fn edition(dir: &Path) -> Result<Fields, String> {
    let (january, march) = (read(dir, &JANUARY, None)?, read(dir, &MARCH, None)?);
    let (old, new) = (cell(&january, "01011")?, cell(&march, "01011")?);
    let misflagged = Stored::open(dir, &JANUARY_MISFLAGGED)?.read(None)?;
    Ok(vec![
        (
            "same_count",
            JsonValue::Bool(old.cell.count == new.cell.count),
        ),
        ("before_rule", text_value(old.rules.all_age)),
        ("before", text_value(source_state(&january, "01011")?)),
        ("since_rule", text_value(new.rules.all_age)),
        ("since", text_value(source_state(&march, "01011")?)),
        (
            "before_with_the_later_flag",
            int(misflagged.err().map_or(0, DemandError::code)),
        ),
    ])
}

fn zero(dir: &Path) -> Result<Fields, String> {
    let march = read(dir, &MARCH, None)?;
    let (zero, hidden) = (cell(&march, "01005")?, cell(&march, "01003")?);
    let view = view(&march, &[STATE])?;
    let (zero_row, hidden_row) = (row(&view, "01005")?, row(&view, "01003")?);
    let withheld = |row: &ReleaseViewRow| {
        matches!(row.count, ReleaseCount::Withheld(_))
            && row.source_cell.is_none()
            && row.reliability.is_none()
    };
    Ok(vec![
        ("zero", JsonValue::str(count(zero.cell.count))),
        ("suppressed", JsonValue::str(count(hidden.cell.count))),
        (
            "published",
            JsonValue::Bool(!(withheld(zero_row) && withheld(hidden_row))),
        ),
        (
            "told_apart",
            JsonValue::Bool(zero_row.count != hidden_row.count || zero_row.rate != hidden_row.rate),
        ),
        ("zero_requested", int(asked(&march, &["01005"])?)),
        ("suppressed_requested", int(asked(&march, &["01003"])?)),
    ])
}

fn infant(dir: &Path) -> Result<Fields, String> {
    let (all, infant) = (read(dir, &MARCH, None)?, read(dir, &INFANT, None)?);
    let rules = &cell(&infant, "01001")?.rules;
    let misflagged = Stored::open(dir, &INFANT_MISFLAGGED)?.read(None)?;
    Ok(vec![
        (
            "one_table",
            JsonValue::Bool(rules == &cell(&all, "01001")?.rules),
        ),
        ("all_age_rule", text_value(rules.all_age)),
        ("infant_rule", text_value(rules.infant)),
        ("all_age", text_value(source_state(&all, "01001")?)),
        ("infant", text_value(source_state(&infant, "01001")?)),
        (
            "infant_with_the_general_flag",
            int(misflagged.err().map_or(0, DemandError::code)),
        ),
    ])
}

fn complement(dir: &Path) -> Result<Fields, String> {
    let (january, march) = (read(dir, &JANUARY, None)?, read(dir, &MARCH, None)?);
    let others = ["01001", "01007", "01009", "01011"];
    let with_total: Vec<&str> = others.into_iter().chain([STATE]).collect();
    // County 01009 has 10 deaths in January, which is no small count, and a hidden 9 in March. Each
    // view alone is safe. After January's, March's would tell that its hidden cell came down from 10.
    let mask = [STATE, "01011"];
    let mut history = plan(&january, &mask)?;
    let first = preview(&history, &january, &january.cells)
        .map_err(|code| format!("January's view refused {code}"))?;
    history.retain(first).map_err(err)?;
    let after = preview(&history, &march, &march.cells).err().unwrap_or(0);
    Ok(vec![
        // 68 less 12, 30, 10 and 12 leaves 4 deaths for two counties.
        ("counties_without_the_total", int(asked(&january, &others)?)),
        (
            "total_beside_the_other_counties",
            int(asked(&january, &with_total)?),
        ),
        ("march_alone", int(asked(&march, &mask)?)),
        ("march_after_january", int(after)),
    ])
}

fn coarser_total(dir: &Path) -> Result<Fields, String> {
    let march = read(dir, &MARCH, None)?;
    let view = view(&march, &[STATE])?;
    let exact: Vec<&str> = view
        .rows()
        .iter()
        .filter(|row| matches!(row.count, ReleaseCount::Exact(_)))
        .map(|row| row.key.geo.as_str())
        .collect();
    let hidden = |cells: &[ReleaseInputCell]| {
        cells
            .iter()
            .find(|input| input.cell.key.geo == "01003")
            .map(|input| (input.cell.count, input.cell.source_support))
    };
    let state = row(&view, STATE)?;
    Ok(vec![
        ("shown", JsonValue::str(exact.join(","))),
        ("total", text_value(state.count)),
        (
            "total_rate_shown",
            JsonValue::Bool(matches!(state.rate, ReleaseRate::Source { .. })),
        ),
        (
            "cell",
            JsonValue::str(count(cell(&march, "01003")?.cell.count)),
        ),
        (
            "interval_unchanged",
            JsonValue::Bool(
                hidden(view.retained_inputs()) == hidden(&march.cells)
                    && hidden(&march.cells) == Some((CountCell::wonder_suppressed(), Some((1, 9)))),
            ),
        ),
    ])
}

fn floor(dir: &Path) -> Result<Fields, String> {
    let march = read(dir, &MARCH, None)?;
    let shown = view(&march, &["01001", "01007"])?;
    let (eleven, plenty) = (row(&shown, "01001")?, row(&shown, "01007")?);
    let table = editions()?;
    let edition = table
        .in_force(CivilDate::new(2026, 3, 7).map_err(err)?)
        .map_err(err)?;
    let verdict = |deaths, rate: RateCell| -> Result<u16, String> {
        let mut changed = cell(&march, "01001")?.cell.clone();
        changed.count = CountCell::Observed(deaths);
        changed.rate = rate;
        Ok(edition
            .check_verdict(march.measure, &changed)
            .err()
            .map_or(0, DemandError::code))
    };
    let numeric = cell(&march, "01001")?.cell.rate.clone();
    let mut eight = march.cells.clone();
    for input in &mut eight {
        if input.cell.key.geo == "01001" {
            input.cell.count = CountCell::Observed(8);
        }
    }
    Ok(vec![
        ("source", text_value(source_state(&march, "01001")?)),
        ("count_shown", text_value(eleven.count)),
        (
            "rate_withheld_by_the_floor",
            JsonValue::Bool(
                eleven.rate == ReleaseRate::Withheld(RateWithholding::ProgramMinimumDeaths),
            ),
        ),
        (
            "rate_on_31_shown",
            JsonValue::Bool(matches!(plenty.rate, ReleaseRate::Source { .. })),
        ),
        ("source_verdict_on_8", int(verdict(8, numeric.clone())?)),
        (
            "floor_written_on_8",
            int(verdict(8, RateCell::UnreliableBySource)?),
        ),
        (
            "floor_written_on_11",
            int(verdict(11, RateCell::UnreliableBySource)?),
        ),
        ("source_verdict_on_7", int(verdict(7, numeric)?)),
        (
            "view_of_8",
            int(preview(&plan(&march, &["01001"])?, &march, &eight)
                .err()
                .unwrap_or(0)),
        ),
    ])
}

/// A protected interval one narrower than the program's own is refused with its whole view. It is
/// built from the program's own bounds: audit:data-open-m0 admits no written-out narrower interval
/// anywhere in the code, a refusal test included.
fn narrowed(dir: &Path) -> Result<Fields, String> {
    let march = read(dir, &MARCH, None)?;
    let history = plan(&march, &[STATE])?;
    let mut cells = march.cells.clone();
    let as_read = preview(&history, &march, &cells).err().unwrap_or(0);
    for input in &mut cells {
        if input.cell.key.geo == "01003" {
            input.cell.count = CountCell::Suppressed {
                lo: WONDER_SUPPRESSED_LO + 1,
                hi: WONDER_SUPPRESSED_HI,
            };
        }
    }
    let narrowed = preview(&history, &march, &cells).err().unwrap_or(0);
    Ok(vec![("as_read", int(as_read)), ("narrowed", int(narrowed))])
}

/// The stored January export with 12 deaths rewritten as 13 no longer imports under its pin.
fn changed_snapshot(dir: &Path) -> Result<Fields, String> {
    let as_stored = Stored::with(dir, &JANUARY, |bytes| bytes)?;
    let changed = Stored::with(dir, &JANUARY, |bytes| {
        String::from_utf8_lossy(&bytes)
            .replacen("\t12\t", "\t13\t", 1)
            .into_bytes()
    })?;
    let code = |stored: Result<Stored, DemandError>| int(stored.err().map_or(0, DemandError::code));
    Ok(vec![
        ("as_stored", code(as_stored)),
        ("changed", code(changed)),
    ])
}

fn run(phase: &str, root: &Path, repo_root: &Path) -> Result<(i32, String, String), String> {
    let dir = root.join(DIR);
    let (case, inputs, fields): (_, &[&Export], _) = match phase {
        "seed" => return seed(&dir, repo_root).map(|out| (0, out, String::new())),
        "thresholds" => ("thresholds", &[], thresholds()?),
        "a-correction" => ("a", &[&JANUARY, &MARCH], correction(&dir)?),
        "b-edition" => (
            "b",
            &[&JANUARY, &MARCH, &JANUARY_MISFLAGGED],
            edition(&dir)?,
        ),
        "c-zero" => ("c", &[&MARCH], zero(&dir)?),
        "d-infant" => ("d", &[&MARCH, &INFANT, &INFANT_MISFLAGGED], infant(&dir)?),
        "e-complement" => ("e", &[&JANUARY, &MARCH], complement(&dir)?),
        "f-coarser-total" => ("f", &[&MARCH], coarser_total(&dir)?),
        "g-floor" => ("g", &[&MARCH], floor(&dir)?),
        "neg-narrowed" => ("narrowed interval", &[&MARCH], narrowed(&dir)?),
        "neg-changed-snapshot" => ("changed snapshot", &[&JANUARY], changed_snapshot(&dir)?),
        "unchanged" => {
            let kept = fs::read_to_string(dir.join("stores.txt")).map_err(err)? == stores(&dir)?;
            (
                "stored captures",
                &[],
                vec![("unchanged", JsonValue::Bool(kept))],
            )
        }
        _ => {
            return Ok((
                2,
                String::new(),
                format!("FDCARE-REF-346: unknown phase '{phase}'\n{USAGE}"),
            ));
        }
    };
    let inputs = inputs
        .iter()
        .map(|export| {
            // What the capture holds, free of the capture clock.
            let content = Stored::open(&dir, export)?.snapshot()?.normalized_digest();
            Ok(format!("\"{}\":\"{content}\"", export.name))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let observed = fields
        .iter()
        .map(|(name, value)| format!("\"{name}\":{}", value.to_canonical_json()))
        .collect::<Vec<_>>()
        .join(",");
    Ok((
        0,
        format!(
            "{{\"case\":\"{case}\",\"seed\":{SEED},\"inputs\":{{{}}},\"observed\":{{{observed}}}}}\n",
            inputs.join(",")
        ),
        String::new(),
    ))
}

/// Phase entry point used by the shared harness.
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    repo_root: &Path,
) -> (i32, String, String) {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    world_dir
        .canonicalize()
        .map_err(err)
        .and_then(|root| run(phase, &root, repo_root))
        .unwrap_or_else(|e| {
            (
                5,
                String::new(),
                format!("cdc-editions fixture failed: {e}\n"),
            )
        })
}

/// CLI entry point for `xtask cdc-editions-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/cdc-editions-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (
            5,
            String::new(),
            format!("cdc-editions fixture sandbox: {e}\n"),
        );
    }
    execute_in_sandbox(args, &world_dir, repo_root)
}

/// `e2e:cdc-editions`: the seven cases of `GATE-DATA-02`, their thresholds and two negatives.
#[must_use]
pub fn e2e_script() -> Script {
    let step = |phase: &str, observed: &[(&str, JsonValue)]| {
        let expect = observed
            .iter()
            .try_fold(Expect::ok(), |expect, (name, value)| {
                expect.with_json_path(&format!("/observed/{name}"), value.clone())
            })
            .expect("cdc-editions expectation");
        Step::new(
            phase,
            vec!["xtask".into(), "cdc-editions-fixture".into(), phase.into()],
            expect,
        )
    };
    let yes = || JsonValue::Bool(true);
    let no = || JsonValue::Bool(false);
    let n = |value: i128| JsonValue::Int(value);
    let s = |value: &str| JsonValue::str(value);
    Script {
        name: "cdc-editions".to_owned(),
        description: "GATE-DATA-02: captured exports of the provisional database read under the edition in force at each vintage. 12 to 11 is a signed revision; one count of 12 is flagged by the earlier edition and not by the later; zero, suppressed, infant and all-age stay distinct; neither a state total nor an earlier vintage gives a hidden cell away; the program's floor is never the source's verdict".to_owned(),
        world_id: "sim-cdc-editions-001".to_owned(),
        seed: SEED,
        steps: vec![
            Step::new(
                "seed",
                vec!["xtask".into(), "cdc-editions-fixture".into(), "seed".into()],
                Expect::ok()
                    .with_json_path("/captures", n(5))
                    .expect("cdc-editions seed expectation"),
            ),
            // 0, 7, 8, 9, 10, 19 and 20 deaths. A rate of zero has no relative width.
            step("thresholds", &[("before", s("UUUUUUR")), ("since", s("nURRRRR")), ("program", s("UUUUUUR")), ("before_from", n(20)), ("since_from", n(8))]),
            step("a-correction", &[("count", s("Observed(11)")), ("revision", n(-1)), ("earlier_count", s("Observed(12)")), ("earlier_vintage_kept", yes()), ("same_key", yes()), ("revision_into_suppression", no())]),
            step("b-edition", &[("same_count", yes()), ("before_rule", s("Some(MinDeaths(20))")), ("before", s("Unreliable")), ("since_rule", s("Some(MaxRelativeCiWidth { pct: 160 })")), ("since", s("Reliable")), ("before_with_the_later_flag", n(271))]),
            step("c-zero", &[("zero", s("Observed(0)")), ("suppressed", s("Suppressed[0,9]")), ("published", no()), ("told_apart", no()), ("zero_requested", n(255)), ("suppressed_requested", n(255))]),
            step("d-infant", &[("one_table", yes()), ("all_age_rule", s("Some(MaxRelativeCiWidth { pct: 160 })")), ("infant_rule", s("Some(MinDeaths(20))")), ("all_age", s("Reliable")), ("infant", s("Unreliable")), ("infant_with_the_general_flag", n(271))]),
            step("e-complement", &[("counties_without_the_total", n(0)), ("total_beside_the_other_counties", n(255)), ("march_alone", n(0)), ("march_after_january", n(255))]),
            step("f-coarser-total", &[("shown", s(STATE)), ("total", s("Exact(68)")), ("total_rate_shown", yes()), ("cell", s("Suppressed[0,9]")), ("interval_unchanged", yes())]),
            step("g-floor", &[("source", s("Reliable")), ("count_shown", s("Exact(11)")), ("rate_withheld_by_the_floor", yes()), ("rate_on_31_shown", yes()), ("source_verdict_on_8", n(0)), ("floor_written_on_8", n(271)), ("floor_written_on_11", n(271)), ("source_verdict_on_7", n(271)), ("view_of_8", n(255))]),
            step("neg-narrowed", &[("as_read", n(0)), ("narrowed", n(255))]),
            step("neg-changed-snapshot", &[("as_stored", n(0)), ("changed", n(251))]),
            step("unchanged", &[("unchanged", yes())]),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}
