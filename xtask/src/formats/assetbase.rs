//! Golden generator and strict reader for `FMT-ASSETBASE-CORE-1` and `FMT-ASSETBASE-ODBL-1`
//! (BD-043, plan §32.4).
//!
//! A payload is one artifact as written to disk: its manifest line, then its content. Every valid
//! vector comes from `AssetbaseCore::build` or `AssetbaseOdbl::build` over the synthetic catalog
//! below, and every malformed one is such an artifact with one defect. Unless the defect is the
//! digest itself, the manifest is resealed over the altered content, so the row reader has to
//! find the defect. Neither format has an older version; version 0 must be refused.

use std::collections::{BTreeMap, BTreeSet};

use fdcare_core::ids::{ClaimId, Digest32, SiteId, SourceId, VintageRef};
use fdcare_core::rights::assetbase::{
    AssetbaseCatalog, AssetbaseCore, AssetbaseError, AssetbaseOdbl, AttributeRef, CORE_FORMAT,
    CORE_SCHEMA_SIGNATURE, CatalogSource, CoreSiteRecord, MAX_ATTRIBUTES, ODBL_FORMAT,
    ODBL_SCHEMA_SIGNATURE, OdblGeom, OsmFeatureKind, PARTS_HEADER, SiteKindTag,
};
use fdcare_core::rights::{AccessState, InputRole, LineageNode, OdblClass, SourceRights};
use fdcare_ledger::formats::{N_MINUS_1_NONE_TOKEN, bytes_to_hex};

use super::toml_basic_string;

const REGISTER: &str = "synthetic-register";
const LICENSING: &str = "synthetic-licensing";
const GEOMETRY: &str = "synthetic-geometry";
const VINTAGE: &str = "synthetic-2026q1";

pub(super) const FORMATS: [&str; 2] = [CORE_FORMAT, ODBL_FORMAT];

/// One golden vector. `code` is the refusal a malformed payload must produce.
pub(super) struct Vector {
    pub name: &'static str,
    pub kind: &'static str,
    pub code: Option<u16>,
    pub payload: String,
    note: &'static str,
}

/// What the head of a golden says about its format.
pub(super) struct Golden {
    pub id: &'static str,
    pub bead: &'static str,
    pub codec: &'static str,
    pub kind: &'static str,
    pub decoder_crate: &'static str,
    pub decoder_module: &'static str,
    pub signature: &'static str,
}

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn digest(label: &str) -> Digest32 {
    Digest32::blake3(format!("fdcare:formats:assetbase:{label}").as_bytes())
}

fn claim(label: &str) -> ClaimId {
    ClaimId::from_digest(digest(label))
}

fn source_id(id: &str) -> Result<SourceId, String> {
    SourceId::mint(id).map_err(err)
}

fn vintage() -> Result<VintageRef, String> {
    VintageRef::mint(VINTAGE).map_err(err)
}

/// Two core sources and one ODbL source, all synthetic.
fn catalog() -> Result<AssetbaseCatalog, String> {
    let source = |id: &str, access: AccessState, odbl: bool| -> Result<CatalogSource, String> {
        let lineage = LineageNode {
            inputs: vec![(digest(&format!("input:{id}")), InputRole::ValueSource)],
            transform: digest("transform"),
            odbl: if odbl {
                OdblClass::DerivativeDatabase
            } else {
                OdblClass::NotDerived
            },
        };
        let rights = if odbl {
            SourceRights::odbl_t1_sa(lineage.digest(), digest("terms"), digest("attribution"))
        } else {
            SourceRights::public_core(lineage.digest(), digest("terms"))
        };
        Ok(CatalogSource {
            source: source_id(id)?,
            vintage: vintage()?,
            manifest: digest(&format!("manifest:{id}")),
            access,
            rights,
            lineage,
        })
    };
    AssetbaseCatalog::new(vec![
        source(REGISTER, AccessState::BulkDownload, false)?,
        source(LICENSING, AccessState::PublicOnRequest, false)?,
        source(GEOMETRY, AccessState::BulkDownload, true)?,
    ])
    .map_err(err)
}

fn site(id: u64, kind: SiteKindTag, attributes: &[(&str, &str)]) -> Result<CoreSiteRecord, String> {
    let mut attrs = BTreeMap::new();
    for (name, source) in attributes {
        attrs.insert(
            (*name).to_owned(),
            AttributeRef {
                claim: claim(&format!("{id}:{name}")),
                source: source_id(source)?,
            },
        );
    }
    Ok(CoreSiteRecord {
        id: SiteId::mint(id),
        kind,
        loc: claim(&format!("{id}:location")),
        operator: None,
        attrs,
        source: source_id(REGISTER)?,
        source_vintage: vintage()?,
    })
}

fn core(sites: Vec<CoreSiteRecord>) -> Result<AssetbaseCore, String> {
    AssetbaseCore::build(sites, &catalog()?, digest("producer")).map_err(err)
}

fn typical_core() -> Result<AssetbaseCore, String> {
    let mut home = site(
        20,
        SiteKindTag::FuneralEstablishment,
        &[("operating-status", LICENSING), ("capacity", REGISTER)],
    )?;
    home.operator = Some(claim("20:operator"));
    core(vec![
        home,
        site(10, SiteKindTag::Cemetery, &[("acres", REGISTER)])?,
        site(
            30,
            SiteKindTag::Combination(BTreeSet::from([
                SiteKindTag::Crematory,
                SiteKindTag::FuneralEstablishment,
            ])),
            &[],
        )?,
    ])
}

fn boundary_core() -> Result<AssetbaseCore, String> {
    let kinds = [
        SiteKindTag::Cemetery,
        SiteKindTag::FuneralEstablishment,
        SiteKindTag::Crematory,
        SiteKindTag::HydrolysisFacility,
        SiteKindTag::NorFacility,
        SiteKindTag::CareCentre,
        SiteKindTag::TransferService,
    ];
    let mut sites = Vec::new();
    for (id, kind) in (0u64..).zip(kinds.clone()) {
        sites.push(site(id, kind, &[])?);
    }
    let widest = "a".repeat(128);
    let names: Vec<String> = (1..MAX_ATTRIBUTES)
        .map(|n| format!("attribute-{n:02}"))
        .chain([widest])
        .collect();
    let attributes: Vec<(&str, &str)> =
        names.iter().map(|name| (name.as_str(), REGISTER)).collect();
    sites.push(site(
        u64::MAX,
        SiteKindTag::Combination(BTreeSet::from(kinds)),
        &attributes,
    )?);
    core(sites)
}

/// The typical vintage once more, its three sites in two parts.
fn listed_core() -> Result<AssetbaseCore, String> {
    let sites = typical_core()?.sites().to_vec();
    let parts = sites
        .chunks(2)
        .map(|part| core(part.to_vec()))
        .collect::<Result<Vec<_>, _>>()?;
    AssetbaseCore::join(parts, &catalog()?).map_err(err)
}

fn point(feature: OsmFeatureKind, osm_id: u64, at: (i32, i32)) -> Result<OdblGeom, String> {
    Ok(OdblGeom {
        source: source_id(GEOMETRY)?,
        source_vintage: vintage()?,
        feature,
        osm_id,
        latitude_e7: at.0,
        longitude_e7: at.1,
    })
}

fn odbl(points: Vec<(u64, OdblGeom)>) -> Result<AssetbaseOdbl, String> {
    let points = points
        .into_iter()
        .map(|(id, point)| (SiteId::mint(id), point))
        .collect();
    AssetbaseOdbl::build(&typical_core()?, points, &catalog()?, digest("producer")).map_err(err)
}

fn join(manifest: Vec<u8>, content: &[u8]) -> Result<String, String> {
    let mut bytes = manifest;
    bytes.extend_from_slice(content);
    String::from_utf8(bytes).map_err(err)
}

fn core_payload(artifact: &AssetbaseCore) -> Result<String, String> {
    join(artifact.manifest_bytes(), artifact.content())
}

fn odbl_payload(artifact: &AssetbaseOdbl) -> Result<String, String> {
    join(artifact.manifest_bytes(), artifact.content())
}

pub(super) fn split(payload: &str) -> Result<(&str, &str), String> {
    let end = payload
        .find('\n')
        .ok_or("the golden payload has no manifest line")?
        + 1;
    Ok(payload.split_at(end))
}

/// Read one payload with the production reader. ODbL payloads join the typical core artifact. A list
/// of parts is read by itself; opening the parts is tested where they are.
fn open(format_id: &str, payload: &str) -> Result<Result<(), AssetbaseError>, String> {
    let (manifest, content) = split(payload)?;
    let (manifest, content) = (manifest.as_bytes(), content.as_bytes());
    let pin = Digest32::blake3(manifest);
    let catalog = catalog()?;
    Ok(if format_id != CORE_FORMAT {
        AssetbaseOdbl::open(manifest, pin, content, &catalog, &typical_core()?).map(|_| ())
    } else if content.starts_with(PARTS_HEADER.as_bytes()) {
        AssetbaseCore::listed_parts(manifest, pin, content, &catalog).map(|_| ())
    } else {
        AssetbaseCore::open(manifest, pin, content, &catalog).map(|_| ())
    })
}

/// `Ok(false)`: a valid payload never uses an older version, because there is none.
pub(super) fn validate(format_id: &str, payload: &str) -> Result<bool, String> {
    open(format_id, payload)?
        .map(|()| false)
        .map_err(|e| format!("{format_id} refused {}: {e}", e.code()))
}

pub(super) fn swap(text: &str, from: &str, to: &str) -> Result<String, String> {
    if from == to || !text.contains(from) {
        return Err(format!(
            "golden edit target {from:?} is absent or unchanged"
        ));
    }
    Ok(text.replacen(from, to, 1))
}

/// Replace the content and point the manifest at the new bytes.
pub(super) fn reseal(payload: &str, content: &str) -> Result<String, String> {
    let (manifest, old) = split(payload)?;
    let hex = |text: &str| Digest32::blake3(text.as_bytes()).to_hex();
    Ok(swap(manifest, &hex(old), &hex(content))? + content)
}

pub(super) fn reseal_swap(payload: &str, from: &str, to: &str) -> Result<String, String> {
    let (_, content) = split(payload)?;
    reseal(payload, &swap(content, from, to)?)
}

/// Exchange content lines `a` and `b`.
pub(super) fn reseal_order(payload: &str, a: usize, b: usize) -> Result<String, String> {
    let (_, content) = split(payload)?;
    let mut lines: Vec<&str> = content.lines().collect();
    if a.max(b) >= lines.len() {
        return Err("the golden payload has too few lines to reorder".to_owned());
    }
    lines.swap(a, b);
    reseal(payload, &(lines.join("\n") + "\n"))
}

pub(super) fn bad(name: &'static str, code: u16, payload: String, note: &'static str) -> Vector {
    Vector {
        name,
        kind: "malformed",
        code: Some(code),
        payload,
        note,
    }
}

pub(super) fn good(kind: &'static str, payload: String, note: &'static str) -> Vector {
    Vector {
        name: kind,
        kind,
        code: None,
        payload,
        note,
    }
}

fn core_vectors() -> Result<Vec<Vector>, String> {
    let minimal = core_payload(&core(vec![site(1, SiteKindTag::Cemetery, &[])?])?)?;
    let typical = core_payload(&typical_core()?)?;
    let boundary = core_payload(&boundary_core()?)?;
    let listed = core_payload(&listed_core()?)?;
    let (_, list) = split(&listed)?;
    let parts: Vec<&str> = list.lines().skip(1).collect();
    let [first, second] = parts[..] else {
        return Err("the listed core artifact does not name two parts".to_owned());
    };
    let location = claim("1:location").as_digest().to_hex();
    let register = format!(",{REGISTER},{VINTAGE}\n");
    let (_, one_row) = split(&minimal)?;
    let row = one_row
        .lines()
        .nth(1)
        .ok_or("the minimal core artifact has no row")?;
    Ok(vec![
        good(
            "minimal",
            minimal.clone(),
            "one cemetery, no operator, no attribute",
        ),
        good(
            "typical",
            typical.clone(),
            "three sites from two sources: a cemetery, a funeral home with an operator, a combined facility",
        ),
        good(
            "boundary",
            boundary,
            "site ids 0 and u64::MAX, every site kind, a seven-way combination, 64 attributes, a 128-byte attribute name",
        ),
        Vector {
            name: "typical_in_parts",
            ..good(
                "typical",
                listed.clone(),
                "the typical vintage as the list of its two parts, of two sites and one",
            )
        },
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
            "malformed_duplicate_manifest_key",
            251,
            swap(&minimal, "\"version\":1", "\"version\":1,\"version\":1")?,
            "a manifest key twice",
        ),
        bad(
            "malformed_content_digest",
            235,
            swap(&minimal, ",Cemetery,", ",Crematory,")?,
            "content changed, manifest not resealed",
        ),
        bad(
            "malformed_header",
            251,
            reseal_swap(&minimal, "record,site_id", "site_id,record")?,
            "columns out of order",
        ),
        bad(
            "malformed_missing_column",
            251,
            reseal_swap(&minimal, &register, &format!(",{REGISTER}\n"))?,
            "a row with eight fields",
        ),
        bad(
            "malformed_crlf",
            251,
            reseal_swap(&minimal, "\n", "\r\n")?,
            "carriage return",
        ),
        bad(
            "malformed_leading_zero_site",
            251,
            reseal_swap(&minimal, "SiteId:1,", "SiteId:01,")?,
            "a second spelling of the same site id",
        ),
        bad(
            "malformed_uppercase_claim",
            251,
            reseal_swap(&minimal, &location, &location.to_ascii_uppercase())?,
            "non-canonical uppercase hex",
        ),
        bad(
            "malformed_unknown_kind",
            251,
            reseal_swap(&minimal, ",Cemetery,", ",Graveyard,")?,
            "a site kind the format does not define",
        ),
        bad(
            "malformed_unsorted_sites",
            251,
            reseal(
                &minimal,
                &format!("{}{row}\n", swap(one_row, "SiteId:1,", "SiteId:2,")?),
            )?,
            "sites out of ascending id order",
        ),
        bad(
            "malformed_unsorted_attributes",
            251,
            reseal_order(&typical, 4, 5)?,
            "attributes out of ascending name order",
        ),
        bad(
            "malformed_duplicate_site",
            701,
            reseal(&minimal, &format!("{one_row}{row}\n"))?,
            "the same site twice",
        ),
        bad(
            "malformed_vintage",
            252,
            reseal_swap(&minimal, VINTAGE, "synthetic-2025q4")?,
            "a row vintage the catalog does not hold",
        ),
        bad(
            "malformed_unknown_source",
            250,
            reseal_swap(&minimal, REGISTER, "synthetic-absent")?,
            "a source absent from the catalog",
        ),
        bad(
            "malformed_osm_id",
            254,
            reseal_swap(&typical, ",acres,", ",osm_id,")?,
            "an OpenStreetMap identifier in the core artifact",
        ),
        bad(
            "malformed_odbl_value",
            253,
            reseal_swap(&typical, ",acres,", ",odbl-acres,")?,
            "an ODbL-derived value in the core artifact",
        ),
        bad(
            "malformed_one_part",
            251,
            reseal_swap(&listed, &format!("{second}\n"), "")?,
            "a list of one part, which is that part",
        ),
        bad(
            "malformed_part_twice",
            251,
            reseal_swap(&listed, second, first)?,
            "one part listed twice",
        ),
        bad(
            "malformed_part_count",
            251,
            reseal_swap(&listed, second, &second.replace(",1", ",01"))?,
            "a count of sites with a leading zero",
        ),
    ])
}

fn odbl_vectors() -> Result<Vec<Vector>, String> {
    use OsmFeatureKind::{Node, Relation, Way};
    let minimal = odbl_payload(&odbl(vec![(10, point(Node, 1, (0, 0))?)])?)?;
    let typical = odbl_payload(&odbl(vec![
        (20, point(Way, 777_000_001, (302_672_000, -977_431_000))?),
        (10, point(Node, 777_000_002, (437_001_000, -794_163_000))?),
    ])?)?;
    let boundary = odbl_payload(&odbl(vec![
        (10, point(Node, 1, (-900_000_000, -1_800_000_000))?),
        (20, point(Way, u64::MAX, (900_000_000, 1_800_000_000))?),
        (30, point(Relation, 1, (-1, 1))?),
    ])?)?;
    let (_, one_row) = split(&minimal)?;
    let other_core = core(vec![site(10, SiteKindTag::Cemetery, &[])?])?
        .digest()
        .to_hex();
    let this_core = typical_core()?.digest().to_hex();
    Ok(vec![
        good(
            "minimal",
            minimal.clone(),
            "one node at 0,0 joined to one core site",
        ),
        good(
            "typical",
            typical.clone(),
            "a way and a node joined to two core sites",
        ),
        good(
            "boundary",
            boundary,
            "both latitude and longitude limits, osm_id u64::MAX, a relation",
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
            "malformed_core_digest",
            235,
            swap(&minimal, &this_core, &other_core)?,
            "pinned to another core artifact",
        ),
        bad(
            "malformed_content_digest",
            235,
            swap(&minimal, "\"osm_id\":1,", "\"osm_id\":2,")?,
            "content changed, manifest not resealed",
        ),
        bad(
            "malformed_whitespace",
            251,
            reseal_swap(&minimal, "\"osm_id\":1", "\"osm_id\": 1")?,
            "a space inside a row",
        ),
        bad(
            "malformed_duplicate_key",
            251,
            reseal_swap(&minimal, "\"osm_id\":1", "\"osm_id\":1,\"osm_id\":1")?,
            "a row key twice",
        ),
        bad(
            "malformed_missing_key",
            251,
            reseal_swap(&minimal, "\"osm_id\":1,", "")?,
            "osm_id absent",
        ),
        bad(
            "malformed_leading_zero",
            251,
            reseal_swap(&minimal, "\"osm_id\":1", "\"osm_id\":01")?,
            "a second spelling of the same number",
        ),
        bad(
            "malformed_fraction",
            251,
            reseal_swap(&minimal, "\"latitude_e7\":0", "\"latitude_e7\":0.5")?,
            "coordinates are whole ten-millionths of a degree",
        ),
        bad(
            "malformed_latitude",
            251,
            reseal_swap(&minimal, "\"latitude_e7\":0", "\"latitude_e7\":900000001")?,
            "beyond the pole",
        ),
        bad(
            "malformed_osm_id_zero",
            251,
            reseal_swap(&minimal, "\"osm_id\":1", "\"osm_id\":0")?,
            "zero is not an OpenStreetMap id",
        ),
        bad(
            "malformed_feature",
            251,
            reseal_swap(&minimal, "\"Node\"", "\"Area\"")?,
            "a feature kind the format does not define",
        ),
        bad(
            "malformed_unsorted_sites",
            251,
            reseal_order(&typical, 0, 1)?,
            "sites out of ascending id order",
        ),
        bad(
            "malformed_duplicate_site",
            251,
            reseal(&minimal, &format!("{one_row}{one_row}"))?,
            "the same site twice",
        ),
        bad(
            "malformed_unjoined_site",
            254,
            reseal_swap(&minimal, "SiteId:10", "SiteId:11")?,
            "a site the core artifact does not hold",
        ),
        bad(
            "malformed_raw_join_key",
            254,
            reseal_swap(&minimal, "SiteId:10", "way:10")?,
            "a join key that is not an opaque site id",
        ),
        bad(
            "malformed_vintage",
            252,
            reseal_swap(&minimal, VINTAGE, "synthetic-2025q4")?,
            "a row vintage the catalog does not hold",
        ),
        bad(
            "malformed_core_source",
            265,
            reseal_swap(&minimal, GEOMETRY, REGISTER)?,
            "geometry attributed to a source without ODbL terms",
        ),
    ])
}

pub(super) fn vectors(format_id: &str) -> Result<Vec<Vector>, String> {
    match format_id {
        CORE_FORMAT => core_vectors(),
        ODBL_FORMAT => odbl_vectors(),
        other => Err(format!("'{other}' is not an assetbase format")),
    }
}

/// The golden fixture text for either format.
pub(super) fn golden_toml(format_id: &str) -> Result<String, String> {
    let (id, signature, codec, kind) = if format_id == CORE_FORMAT {
        (
            CORE_FORMAT,
            CORE_SCHEMA_SIGNATURE,
            "text-csv-strict",
            "text_csv",
        )
    } else {
        (
            ODBL_FORMAT,
            ODBL_SCHEMA_SIGNATURE,
            "text-jsonl-strict",
            "text_jsonl",
        )
    };
    Golden {
        id,
        bead: "BD-043",
        codec,
        kind,
        decoder_crate: "fdcare-core",
        decoder_module: "fdcare_core::rights::assetbase",
        signature,
    }
    .render(&vectors(format_id)?)
}

impl Golden {
    pub(super) fn render(&self, vectors: &[Vector]) -> Result<String, String> {
        let hex = |text: &str| Digest32::blake3(text.as_bytes()).to_hex();
        let typical = vectors
            .iter()
            .find(|v| v.kind == "typical")
            .ok_or("no typical vector")?;
        let mut out = format!(
            "# Frozen {codec} format golden fixture (`golden:formats-m0`, ADR-LEDGER-03, {bead}).\n\
             # Generated by `cargo run -p xtask -- freeze-formats --emit-golden {id}` from the real\n\
             # {module} encoder. A payload is the manifest line, then the content.\n\n\
             [format]\nid = \"{id}\"\nowner_section = \"§32.4\"\nowning_bead = \"{bead}\"\n\
             version = 1\nn_minus_1_version = \"{N_MINUS_1_NONE_TOKEN}\"\nkind = \"{kind}\"\n\
             decoder_crate = \"{decoder_crate}\"\ndecoder_module = \"{module}\"\n\
             schema_signature = {signature}\nschema_digest = \"{schema}\"\nsource_digest = \"{source}\"\nvector_count = {count}\n",
            codec = self.codec,
            bead = self.bead,
            id = self.id,
            module = self.decoder_module,
            kind = self.kind,
            decoder_crate = self.decoder_crate,
            signature = toml_basic_string(self.signature),
            schema = hex(self.signature),
            source = hex(&typical.payload),
            count = vectors.len()
        );
        for vector in vectors {
            let note = match vector.code {
                Some(code) => format!("{} (refuses {code})", vector.note),
                None => vector.note.to_owned(),
            };
            out.push_str(&format!(
                "\n[[vector]]\nname = \"{}\"\nkind = \"{}\"\nexpect_ok = {}\nbyte_len = {}\nblake3 = \"{}\"\nhex = \"{}\"\nnote = {}\n",
                vector.name,
                vector.kind,
                vector.code.is_none(),
                vector.payload.len(),
                hex(&vector.payload),
                bytes_to_hex(vector.payload.as_bytes()),
                toml_basic_string(&note)
            ));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_vector_reads_or_refuses_for_its_own_reason() {
        for format_id in FORMATS {
            let mut names = BTreeSet::new();
            for vector in vectors(format_id).expect("vectors") {
                let code = open(format_id, &vector.payload)
                    .expect("framing")
                    .err()
                    .map(|e| e.code());
                assert_eq!(code, vector.code, "{format_id} {}", vector.name);
                assert!(
                    names.insert(vector.name),
                    "{format_id} repeats {}",
                    vector.name
                );
            }
        }
    }

    #[test]
    fn a_payload_without_a_manifest_line_or_under_the_other_format_is_refused() {
        assert!(validate(CORE_FORMAT, "").is_err());
        assert!(validate(CORE_FORMAT, "no newline").is_err());
        for (format, other) in [(CORE_FORMAT, ODBL_FORMAT), (ODBL_FORMAT, CORE_FORMAT)] {
            let vectors = vectors(format).expect("golden vectors");
            let mut valid = vectors
                .iter()
                .filter(|vector| vector.code.is_none())
                .peekable();
            assert!(valid.peek().is_some());
            for Vector { name, payload, .. } in valid {
                assert_eq!(validate(format, payload), Ok(false), "{name}");
                assert!(validate(other, payload).is_err(), "{name} read as {other}");
            }
        }
    }
}
