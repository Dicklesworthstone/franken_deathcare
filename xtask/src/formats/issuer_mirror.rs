//! Golden generator and strict reader for `FMT-ISSUER-MIRROR-1` (BD-040, plan §32.4).
//!
//! Every valid vector comes from `IssuerMirror::build` over the figures below, and every malformed one
//! is such a file with one defect. The figures are ones SCI and Carriage have published or synthetic;
//! the filings, digests and terms around them are made up. Unless the defect is the row digest itself,
//! the header is resealed over the altered rows, so the reader has to find the defect. The format has no
//! older version; version 0 must be refused.

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::SourceRights;
use fdcare_core::rights::issuer_mirror::{
    self, Capture, Cell, Filing, Identity, IssuerMirror, Parts, Published, Rounding,
    SCHEMA_SIGNATURE, Series, Unit,
};
use fdcare_core::rights::source_manifest::SnapshotRefusal;
use fdcare_core::rights::source_manifest::wire::parse_civil_date_iso;
use fdcare_core::time::CivilDate;

use super::assetbase::{Golden, Vector, bad, good, reseal, reseal_order, reseal_swap, split, swap};

pub(super) const FORMAT: &str = issuer_mirror::FORMAT;

const SCI: u32 = 89_089;
const CARRIAGE: u32 = 1_016_281;
const FY2025: &str = "0000089089-26-000001";
const FY2024: &str = "0000089089-25-000001";
const AMENDED: &str = "0001016281-26-000009";

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn digest(label: &str) -> Digest32 {
    Digest32::blake3(format!("fdcare:formats:issuer-mirror:{label}").as_bytes())
}

fn day(text: &str) -> Result<CivilDate, String> {
    parse_civil_date_iso(text, None).map_err(err)
}

/// A mirror under construction. Series are made from the cells that name them.
#[derive(Default)]
struct Draft {
    filings: Vec<Filing>,
    series: Vec<Series>,
    cells: Vec<Cell>,
    identities: Vec<Identity>,
}

impl Draft {
    fn filing(
        &mut self,
        accession: &str,
        issuer_cik: u32,
        form: &str,
        filed: &str,
    ) -> Result<&mut Filing, String> {
        self.filings.push(Filing {
            accession: accession.to_owned(),
            issuer_cik,
            form: form.to_owned(),
            filed: day(filed)?,
            as_of: day("2026-11-30")?,
            stale: false,
            capture: Capture::Captured,
            bundle: digest(&format!("bundle:{accession}")),
            manifest: digest(&format!("manifest:{accession}")),
            document: digest(&format!("document:{accession}")),
            document_sha256: Sha256::digest(accession.as_bytes()),
        });
        self.filings
            .last_mut()
            .ok_or_else(|| "no filing".to_owned())
    }

    /// Add a figure to the last filing. `period` is `start/end`, or one date for a balance.
    fn cell(
        &mut self,
        name: &str,
        (measure, support): (&str, &str),
        unit: Unit,
        base: Option<i16>,
        period: &str,
        value: &str,
    ) -> Result<(), String> {
        let filing = self.filings.last().ok_or("a cell before its filing")?;
        let own = Series {
            id: format!(
                "{measure}.{}{}",
                unit.as_str(),
                base.map_or(String::new(), |year| format!(".{year}"))
            ),
            issuer_cik: filing.issuer_cik,
            measure: measure.to_owned(),
            support: support.to_owned(),
            unit,
            comparable_base_year: base,
        };
        let (start, end) = match period.split_once('/') {
            Some((start, end)) => (Some(day(start)?), day(end)?),
            None => (None, day(period)?),
        };
        let at = 1000 * (self.cells.len() as u64 + 1);
        let pin = |part: &str| digest(&format!("{part}:{}:{name}", filing.accession));
        self.cells.push(Cell {
            accession: filing.accession.clone(),
            cell: name.to_owned(),
            series: own.id.clone(),
            period_start: start,
            period_end: end,
            comparable_base_year: base,
            value: Published::parse(value).map_err(|e| e.detail)?,
            start: at,
            end: at + 40,
            cell_digest: pin("cell"),
            context_digest: pin("context"),
            extraction_digest: pin("extraction"),
        });
        if !self.series.contains(&own) {
            self.series.push(own);
        }
        Ok(())
    }

    /// Add an identity to the last filing.
    fn identity(
        &mut self,
        id: &str,
        rounding: Rounding,
        total: &str,
        terms: &[(&str, i8)],
        residual: &str,
    ) -> Result<(), String> {
        let filing = self.filings.last().ok_or("an identity before its filing")?;
        self.identities.push(Identity {
            accession: filing.accession.clone(),
            id: id.to_owned(),
            rounding,
            total: total.to_owned(),
            residual: Published::parse(residual).map_err(|e| e.detail)?,
            terms: terms
                .iter()
                .map(|(cell, sign)| ((*cell).to_owned(), *sign))
                .collect(),
        });
        Ok(())
    }

    fn payload(self) -> Result<String, String> {
        let parts = Parts {
            recipe: digest("recipe"),
            // The lineage is replaced by the mirror's own.
            rights: SourceRights::public_core(digest("lineage"), digest("terms")),
            filings: self.filings,
            series: self.series,
            cells: self.cells,
            identities: self.identities,
        };
        let mirror = IssuerMirror::build(parts, digest("producer")).map_err(|e| e.detail)?;
        String::from_utf8(mirror.encode()).map_err(err)
    }
}

fn minimal() -> Result<String, String> {
    let mut draft = Draft::default();
    draft.filing(FY2025, SCI, "10-K", "2026-02-12")?;
    let revenue = ("revenue", "consolidated");
    let year = "2025-01-01/2025-12-31";
    draft.cell("total", revenue, Unit::UsdThousands, None, year, "4309234")?;
    draft.payload()
}

fn typical() -> Result<String, String> {
    let mut draft = Draft::default();
    let on = |measure: &'static str| (measure, "consolidated");
    let (this, last) = ("2025-01-01/2025-12-31", "2024-01-01/2024-12-31");
    let (thousands, millions) = (Unit::UsdThousands, Unit::UsdMillions);
    let sum = [("cemetery", 1), ("funeral", 1)];

    draft.filing(FY2024, SCI, "10-K", "2025-02-13")?.capture = Capture::OperatorProvided;
    draft.cell("total", on("revenue"), millions, None, last, "4186.4")?;
    draft.cell("funeral", on("funeral"), millions, None, last, "2324.2")?;
    draft.cell("cemetery", on("cemetery"), millions, None, last, "1862.2")?;
    let services = on("comparable-services");
    draft.cell(
        "services",
        services,
        Unit::Count,
        Some(2024),
        last,
        "347894",
    )?;
    draft.identity("revenue", Rounding::LastDigit, "total", &sum, "0.0")?;

    draft.filing(FY2025, SCI, "10-K", "2026-02-12")?;
    draft.cell("total", on("revenue"), thousands, None, this, "4309234")?;
    draft.cell("funeral", on("funeral"), thousands, None, this, "2405530")?;
    draft.cell("cemetery", on("cemetery"), thousands, None, this, "1903704")?;
    draft.cell(
        "services",
        services,
        Unit::Count,
        Some(2025),
        this,
        "347696",
    )?;
    draft.cell(
        "services-prior",
        services,
        Unit::Count,
        Some(2025),
        last,
        "350607",
    )?;
    draft.cell(
        "cremation",
        on("comparable-cremation-rate"),
        Unit::Percent,
        Some(2025),
        this,
        "64.4",
    )?;
    draft.identity("revenue", Rounding::Exact, "total", &sum, "0")?;
    draft.payload()
}

fn boundary() -> Result<String, String> {
    let mut draft = Draft::default();
    let filing = draft.filing(AMENDED, CARRIAGE, "10-K/A", "2026-11-30")?;
    filing.stale = true;
    filing.capture = Capture::Fixture;
    let widest = "a".repeat(128);
    let (closing, dollars) = ("2026-11-30", Unit::Usd);
    let trust = |measure: &'static str| (measure, "trust");
    let least = "-0.000000000000000001";
    draft.cell(&widest, trust("least"), dollars, None, closing, least)?;
    draft.cell("other", trust("most"), dollars, None, closing, "10")?;
    draft.cell("both", trust("both"), dollars, None, closing, "11")?;
    let terms = [("other", 1), (widest.as_str(), -1)];
    let left = "0.999999999999999999";
    draft.identity("within-one", Rounding::LastDigit, "both", &terms, left)?;
    let gap = [("other", -1)];
    draft.identity("in-conflict", Rounding::Conflicted, "both", &gap, "21")?;
    draft.payload()
}

fn open(payload: &str) -> Result<(), SnapshotRefusal> {
    IssuerMirror::open(payload.as_bytes(), Digest32::blake3(payload.as_bytes())).map(|_| ())
}

/// `Ok(false)`: a valid payload never uses an older version, because there is none.
pub(super) fn validate(payload: &str) -> Result<bool, String> {
    open(payload)
        .map(|()| false)
        .map_err(|e| format!("{FORMAT} refused {}: {}", e.code_num, e.detail))
}

pub(super) fn vectors() -> Result<Vec<Vector>, String> {
    let minimal = minimal()?;
    let typical = typical()?;
    let (_, rows) = split(&minimal)?;
    let row = rows.lines().nth(1).ok_or("the minimal mirror has no row")?;
    let cell = digest(&format!("cell:{FY2025}:total")).to_hex();
    let lineage = {
        let (_, from) = typical
            .split_once("\"lineage\":\"")
            .ok_or("the rights have no lineage")?;
        from.get(..64).ok_or("the lineage is cut short")?.to_owned()
    };
    Ok(vec![
        good("minimal", minimal.clone(), "one filing, one figure"),
        good(
            "typical",
            typical.clone(),
            "two SCI annual reports, one of them handed in by an operator: revenue in thousands and in millions, 2024 comparable services on two bases, and a cremation rate",
        ),
        good(
            "boundary",
            boundary()?,
            "an amended Carriage filing made up for a test and read when stale: a balance with 18 places below zero, a 128-byte cell name, a rounded total missed by almost one, a conflict",
        ),
        bad(
            "malformed_version_0",
            251,
            swap(&minimal, "\"version\":1", "\"version\":0")?,
            "there is no version 0 to read",
        ),
        bad(
            "malformed_unknown_version",
            251,
            swap(&minimal, "\"version\":1", "\"version\":2")?,
            "N+1 version refused",
        ),
        bad(
            "malformed_duplicate_header_key",
            251,
            swap(&minimal, "\"version\":1", "\"version\":1,\"version\":1")?,
            "a header key twice",
        ),
        bad(
            "malformed_unknown_header_key",
            251,
            swap(&minimal, "\"version\":1", "\"version\":1,\"note\":\"x\"")?,
            "a header key the format does not define",
        ),
        bad(
            "malformed_lane",
            265,
            swap(&minimal, "\"CoreT0T1\"", "\"InternalT2\"")?,
            "a lane other than public core",
        ),
        bad(
            "malformed_issuer",
            251,
            minimal.replace("\"issuer_cik\":89089", "\"issuer_cik\":47518"),
            "an issuer outside the lane",
        ),
        bad(
            "malformed_capture",
            251,
            swap(
                &minimal,
                "\"capture\":\"Captured\"",
                "\"capture\":\"Missing\"",
            )?,
            "a filing that was never captured",
        ),
        bad(
            "malformed_lineage",
            251,
            swap(&typical, &lineage, &digest("forged").to_hex())?,
            "a lineage that is not that of the listed filings",
        ),
        bad(
            "malformed_row_digest",
            235,
            swap(&minimal, ",4309234,", ",4309235,")?,
            "a figure changed, header not resealed",
        ),
        bad(
            "malformed_row_count",
            251,
            swap(&minimal, "\"row_count\":1", "\"row_count\":2")?,
            "a count that is not that of the rows",
        ),
        bad(
            "malformed_header",
            251,
            reseal_swap(&minimal, "accession,cell", "cell,accession")?,
            "columns out of order",
        ),
        bad(
            "malformed_missing_column",
            251,
            reseal_swap(&minimal, &format!(",{cell}"), "")?,
            "a row with eleven fields",
        ),
        bad(
            "malformed_crlf",
            251,
            reseal_swap(&minimal, "\n", "\r\n")?,
            "carriage return",
        ),
        bad(
            "malformed_uppercase_digest",
            251,
            reseal_swap(&minimal, &cell, &cell.to_ascii_uppercase())?,
            "non-canonical uppercase hex",
        ),
        bad(
            "malformed_leading_zero",
            251,
            reseal_swap(&minimal, ",4309234,", ",04309234,")?,
            "a second spelling of the same figure",
        ),
        bad(
            "malformed_sign",
            251,
            reseal_swap(&minimal, ",4309234,", ",$4309234,")?,
            "a currency sign in a figure",
        ),
        bad(
            "malformed_duplicate_row",
            251,
            reseal(&minimal, &format!("{rows}{row}\n"))?,
            "the same cell twice",
        ),
        bad(
            "malformed_unsorted_rows",
            251,
            reseal_order(&typical, 1, 2)?,
            "rows out of ascending order",
        ),
        bad(
            "malformed_period",
            251,
            reseal_swap(&minimal, ",2025-12-31,", ",2026-12-31,")?,
            "a period that ends after the filing",
        ),
        bad(
            "malformed_unknown_unit",
            251,
            swap(&minimal, "\"USD_thousands\"", "\"USD_trillions\"")?,
            "a unit the format does not define",
        ),
        bad(
            "malformed_spliced_base",
            261,
            reseal_swap(&typical, ",2024,347894,", ",2025,347894,")?,
            "a row on another comparable base than its series",
        ),
        bad(
            "malformed_plugged_identity",
            144,
            reseal_swap(&typical, ",4309234,", ",4309235,")?,
            "published parts that no longer add up to their total",
        ),
        bad(
            "malformed_hidden_residual",
            144,
            swap(&boundary()?, "\"residual\":\"21\"", "\"residual\":\"0\"")?,
            "a conflict written down as none",
        ),
    ])
}

/// The golden fixture text.
pub(super) fn golden_toml() -> Result<String, String> {
    Golden {
        id: FORMAT,
        bead: "BD-040",
        codec: "text-csv-strict",
        kind: "text_csv",
        decoder_crate: "fdcare-ingest",
        decoder_module: "fdcare_ingest::issuer_mirror",
        signature: SCHEMA_SIGNATURE,
    }
    .render(&vectors()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_vector_reads_or_refuses_for_its_own_reason() {
        let mut names = BTreeSet::new();
        for vector in vectors().expect("vectors") {
            let code = open(&vector.payload).err().map(|e| e.code_num);
            assert_eq!(code, vector.code, "{}", vector.name);
            assert!(names.insert(vector.name), "repeats {}", vector.name);
        }
    }

    #[test]
    fn an_atlas_payload_is_not_an_issuer_mirror() {
        for id in super::super::assetbase::FORMATS {
            for vector in super::super::assetbase::vectors(id).expect("vectors") {
                assert!(validate(&vector.payload).is_err(), "{id} {}", vector.name);
            }
        }
        assert!(validate("").is_err());
        assert!(validate("no newline").is_err());
    }
}
