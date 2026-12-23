//! Builds the issuer mirror (`FMT-ISSUER-MIRROR-1`) from retained filing reproductions.
//!
//! A reviewed recipe says which cell belongs to which series, and nothing else:
//!
//! ```json
//! {"schema":"fdcare.issuer-mirror-recipe/1","series":[
//!   {"id":"sci-services-2025","measure":"comparable-services",
//!    "cells":[{"bundle":"<bundle BLAKE3>","cell":"services-2025"}]}]}
//! ```
//!
//! Every bundle it names is replayed from its original filing. Values, units, supports, periods, base
//! years and published identities all come from that replay, and every cell of a named bundle has to be
//! put in one series, so a figure cannot be dropped quietly. The codec then adds each identity up again
//! by itself. Nothing is fetched and nothing is written.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::path::Path;

use fdcare_core::ids::Digest32;
use fdcare_core::rights::SourceRights;
use fdcare_core::rights::issuer_mirror::{
    Capture, Cell, Filing, Identity, IssuerMirror, MAX_CELLS, MAX_FILINGS, Parts, Published,
    Rounding, Series, Unit,
};
use fdcare_core::rights::source_manifest::wire::{JsonValue, parse_json};

use super::archive::replay_reproduction;
use super::reproduce::{ExactDecimal, ReproductionReport};
use super::{invalid, object, string};
use crate::snapshot::SnapshotRefusal;

pub const MAX_RECIPE_BYTES: usize = 1024 * 1024;
const SCHEMA: &str = "fdcare.issuer-mirror-recipe/1";

fn digest_mismatch() -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-235",
        code_num: 235,
        name: "DigestMismatch",
        exit_code: 8,
        fix: "never repaired in place; verify the original bytes and independent pins",
        source_id: None,
        detail: "the mirror recipe differs from its independent pin".into(),
    }
}

fn fields<'a>(
    value: &'a JsonValue,
    names: &[&str],
) -> Result<&'a BTreeMap<String, JsonValue>, SnapshotRefusal> {
    let fields = object(value)?;
    if fields.len() != names.len() || names.iter().any(|name| !fields.contains_key(*name)) {
        return Err(invalid("the mirror recipe has missing or unknown fields"));
    }
    Ok(fields)
}

fn rows<'a>(
    fields: &'a BTreeMap<String, JsonValue>,
    name: &str,
) -> Result<&'a [JsonValue], SnapshotRefusal> {
    fields
        .get(name)
        .and_then(JsonValue::as_array)
        .filter(|rows| !rows.is_empty() && rows.len() <= MAX_CELLS)
        .ok_or_else(|| invalid(format!("the mirror recipe needs some `{name}`")))
}

/// Where the reviewer put each cell: bundle, then cell, then the series and its measure.
type Placed = BTreeMap<Digest32, BTreeMap<String, (String, String)>>;

fn read_recipe(bytes: &[u8], pin: Digest32) -> Result<Placed, SnapshotRefusal> {
    if bytes.len() > MAX_RECIPE_BYTES {
        return Err(invalid("the mirror recipe is too long"));
    }
    if Digest32::blake3(bytes) != pin {
        return Err(digest_mismatch());
    }
    let recipe = std::str::from_utf8(bytes)
        .ok()
        .and_then(|text| parse_json(text).ok())
        .ok_or_else(|| invalid("the mirror recipe is not JSON"))?;
    let root = fields(&recipe, &["schema", "series"])?;
    if string(root, "schema")? != SCHEMA {
        return Err(invalid("unsupported mirror recipe schema"));
    }
    let mut placed = Placed::new();
    let mut measures = BTreeMap::new();
    for row in rows(root, "series")? {
        let row = fields(row, &["id", "measure", "cells"])?;
        let (id, measure) = (string(row, "id")?, string(row, "measure")?);
        if measures.insert(id, measure).is_some() {
            return Err(invalid(format!("the mirror recipe defines `{id}` twice")));
        }
        for member in rows(row, "cells")? {
            let member = fields(member, &["bundle", "cell"])?;
            let bundle = Digest32::from_hex(string(member, "bundle")?)
                .map_err(|_| invalid("a bundle is named by its BLAKE3 digest"))?;
            let cell = string(member, "cell")?;
            if placed
                .entry(bundle)
                .or_default()
                .insert(cell.to_owned(), (id.to_owned(), measure.to_owned()))
                .is_some()
            {
                return Err(invalid(format!("the mirror recipe places `{cell}` twice")));
            }
        }
    }
    if placed.len() > MAX_FILINGS {
        return Err(invalid("the mirror recipe names too many filings"));
    }
    Ok(placed)
}

fn published(value: ExactDecimal) -> Result<Published, SnapshotRefusal> {
    Published::parse(&value.decimal_string())
}

#[derive(Default)]
struct Gathered {
    rights: Option<SourceRights>,
    filings: Vec<Filing>,
    series: BTreeMap<String, Series>,
    cells: Vec<Cell>,
    identities: Vec<Identity>,
}

impl Gathered {
    fn add(
        &mut self,
        bundle: Digest32,
        report: &ReproductionReport,
        placed: &BTreeMap<String, (String, String)>,
    ) -> Result<(), SnapshotRefusal> {
        let manifest = report.manifest();
        let accession = report.accession();
        // Joining two different terms for one publisher would hide which of them covers a figure.
        if let Some(rights) = &self.rights
            && rights.terms != manifest.rights.terms
        {
            return Err(SnapshotRefusal::terms_drift_quarantined(
                Some(manifest.source_id.clone()),
                "the filings were retained under different SEC terms",
            ));
        }
        self.rights = Some(match self.rights.take() {
            Some(rights) => rights.join(&manifest.rights),
            None => manifest.rights.clone(),
        });
        for cell in report.cells() {
            let (id, measure) = placed.get(cell.id()).ok_or_else(|| {
                invalid(format!(
                    "the recipe leaves out `{}` of {accession}",
                    cell.id()
                ))
            })?;
            let own = Series {
                id: id.clone(),
                issuer_cik: report.issuer_cik(),
                measure: measure.clone(),
                support: cell.support().to_owned(),
                unit: Unit::parse(cell.unit())?,
                comparable_base_year: cell.comparable_base_year(),
            };
            match self.series.entry(id.clone()) {
                Entry::Vacant(entry) => {
                    entry.insert(own);
                }
                // A differing base year is left for the codec, which refuses it by its own code.
                Entry::Occupied(entry) => {
                    let first = entry.get();
                    if (first.issuer_cik, &first.support, first.unit)
                        != (own.issuer_cik, &own.support, own.unit)
                    {
                        return Err(invalid(format!(
                            "`{id}` holds figures of another issuer, support or unit"
                        )));
                    }
                }
            }
            let (start, end) = cell.range();
            let (period_start, period_end) = cell.period();
            self.cells.push(Cell {
                accession: accession.to_owned(),
                cell: cell.id().to_owned(),
                series: id.clone(),
                period_start,
                period_end,
                comparable_base_year: cell.comparable_base_year(),
                value: published(cell.value())?,
                start: start as u64,
                end: end as u64,
                cell_digest: cell.cell_digest(),
                context_digest: cell.context_digest(),
                extraction_digest: cell.extraction_digest(),
            });
        }
        if placed.len() != report.cells().len() {
            return Err(invalid(format!(
                "the recipe names a cell {accession} does not have"
            )));
        }
        for identity in report.identities().iter().chain(report.residuals()) {
            self.identities.push(Identity {
                accession: accession.to_owned(),
                id: identity.id().to_owned(),
                rounding: if identity.conflicted() {
                    Rounding::Conflicted
                } else if identity.last_digit() {
                    Rounding::LastDigit
                } else {
                    Rounding::Exact
                },
                total: identity.total_cell().to_owned(),
                residual: published(identity.residual())?,
                terms: identity.terms().to_vec(),
            });
        }
        self.filings.push(Filing {
            accession: accession.to_owned(),
            issuer_cik: report.issuer_cik(),
            form: report.form().to_owned(),
            filed: report.filed(),
            as_of: report.as_of(),
            stale: manifest.freshness.is_stale(),
            capture: Capture::of(&manifest.capture_status)
                .ok_or_else(|| invalid("a retained filing says it was never captured"))?,
            bundle,
            manifest: manifest.canonical_digest(),
            document: manifest.cas_blake3,
            document_sha256: manifest.content_sha256,
        });
        Ok(())
    }
}

/// Replay every filing the recipe names and build the mirror of their figures.
pub fn mirror_filings(
    root: &Path,
    recipe: &[u8],
    recipe_pin: Digest32,
) -> Result<IssuerMirror, SnapshotRefusal> {
    let mut gathered = Gathered::default();
    for (bundle, placed) in read_recipe(recipe, recipe_pin)? {
        // One report at a time: they hold the text of every cell.
        gathered.add(bundle, &replay_reproduction(root, bundle)?, &placed)?;
    }
    let parts = Parts {
        recipe: recipe_pin,
        rights: gathered
            .rights
            .ok_or_else(|| invalid("the mirror recipe names no filing"))?,
        filings: gathered.filings,
        series: gathered.series.into_values().collect(),
        cells: gathered.cells,
        identities: gathered.identities,
    };
    IssuerMirror::build(parts, crate::producer::closure_digest())
}
