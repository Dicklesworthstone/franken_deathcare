//! Strict codecs for the typed, reference-only crossings; no general CSV or JSON coercion.

use super::*;

const MAX_MANIFEST_BYTES: usize = 64 * 1024;
const MAX_RECORD_BYTES: usize = 4096;

pub(super) fn encode_core(
    sites: &[CoreSiteRecord],
    catalog: &AssetbaseCatalog,
) -> Result<Vec<u8>, AssetbaseError> {
    let mut text = format!("{CORE_HEADER}\n");
    for site in sites {
        encode_site(&mut text, site, catalog)?;
        if text.len() > MAX_CONTENT_BYTES {
            return Err(invalid());
        }
    }
    Ok(text.into_bytes())
}

/// One site row, then its attribute rows.
pub(super) fn encode_site(
    text: &mut String,
    site: &CoreSiteRecord,
    catalog: &AssetbaseCatalog,
) -> Result<(), AssetbaseError> {
    text.push_str(&format!(
        "site,SiteId:{},{},{},{},,,{},{}\n",
        site.id.as_u64(),
        kind_text(&site.kind),
        site.loc.as_digest().to_hex(),
        site.operator
            .map(|claim| claim.as_digest().to_hex())
            .unwrap_or_default(),
        site.source.as_str(),
        site.source_vintage.as_str(),
    ));
    for (attribute, reference) in &site.attrs {
        let source = catalog.source(&reference.source)?;
        text.push_str(&format!(
            "attribute,SiteId:{},,,,{},{},{},{}\n",
            site.id.as_u64(),
            attribute,
            reference.claim.as_digest().to_hex(),
            reference.source.as_str(),
            source.vintage.as_str(),
        ));
    }
    Ok(())
}

pub(super) fn decode_core(
    bytes: &[u8],
    catalog: &AssetbaseCatalog,
) -> Result<Vec<CoreSiteRecord>, AssetbaseError> {
    let text = bounded_text(bytes)?;
    let mut lines = text.lines();
    if lines.next() != Some(CORE_HEADER) {
        return Err(invalid());
    }
    let mut sites: Vec<CoreSiteRecord> = Vec::new();
    let mut positions = BTreeMap::new();
    for line in lines {
        if line.len() > MAX_RECORD_BYTES {
            return Err(invalid());
        }
        let fields: Vec<_> = line.split(',').collect();
        if fields.len() != 9 {
            return Err(invalid());
        }
        let site_id = parse_site(fields[1])?;
        let source = source_id(fields[7])?;
        let vintage = vintage_ref(fields[8])?;
        if catalog.source(&source)?.vintage != vintage {
            return Err(AssetbaseError::new(
                252,
                "row vintage disagrees with its source catalog",
            ));
        }
        match fields[0] {
            "site" => {
                if sites.len() == MAX_SITES || !fields[5].is_empty() || !fields[6].is_empty() {
                    return Err(invalid());
                }
                if positions.insert(site_id, sites.len()).is_some() {
                    return Err(AssetbaseError::new(
                        701,
                        "duplicate site identity requires a recorded merge",
                    ));
                }
                sites.push(CoreSiteRecord {
                    id: site_id,
                    kind: parse_kind(fields[2])?,
                    loc: parse_claim(fields[3])?,
                    operator: if fields[4].is_empty() {
                        None
                    } else {
                        Some(parse_claim(fields[4])?)
                    },
                    attrs: BTreeMap::new(),
                    source,
                    source_vintage: vintage,
                });
            }
            "attribute" => {
                if fields[2..5].iter().any(|field| !field.is_empty()) {
                    return Err(invalid());
                }
                validate_token(fields[5])?;
                let position = positions.get(&site_id).ok_or_else(invalid)?;
                let site = sites.get_mut(*position).ok_or_else(invalid)?;
                if site.attrs.len() == MAX_ATTRIBUTES {
                    return Err(invalid());
                }
                if site
                    .attrs
                    .insert(
                        fields[5].to_owned(),
                        AttributeRef {
                            claim: parse_claim(fields[6])?,
                            source,
                        },
                    )
                    .is_some()
                {
                    return Err(invalid());
                }
            }
            _ => return Err(invalid()),
        }
    }
    Ok(sites)
}

fn kind_text(kind: &SiteKindTag) -> String {
    match kind {
        SiteKindTag::Combination(kinds) => format!(
            "Combination:{}",
            kinds
                .iter()
                .map(SiteKindTag::as_str)
                .collect::<Vec<_>>()
                .join("+")
        ),
        kind => kind.as_str().to_owned(),
    }
}

fn simple_kind(text: &str) -> Result<SiteKindTag, AssetbaseError> {
    match text {
        "Cemetery" => Ok(SiteKindTag::Cemetery),
        "FuneralEstablishment" => Ok(SiteKindTag::FuneralEstablishment),
        "Crematory" => Ok(SiteKindTag::Crematory),
        "HydrolysisFacility" => Ok(SiteKindTag::HydrolysisFacility),
        "NorFacility" => Ok(SiteKindTag::NorFacility),
        "CareCentre" => Ok(SiteKindTag::CareCentre),
        "TransferService" => Ok(SiteKindTag::TransferService),
        _ => Err(invalid()),
    }
}

fn parse_kind(text: &str) -> Result<SiteKindTag, AssetbaseError> {
    if let Some(combined) = text.strip_prefix("Combination:") {
        let mut kinds = BTreeSet::new();
        for token in combined.split('+') {
            if !kinds.insert(simple_kind(token)?) {
                return Err(invalid());
            }
        }
        let kind = SiteKindTag::Combination(kinds);
        kind.validate()?;
        Ok(kind)
    } else {
        simple_kind(text)
    }
}

pub(super) fn encode_odbl(rows: &[(SiteId, OdblGeom)]) -> Result<Vec<u8>, AssetbaseError> {
    let mut text = String::new();
    for (site, geometry) in rows {
        let feature = match geometry.feature {
            OsmFeatureKind::Node => "Node",
            OsmFeatureKind::Way => "Way",
            OsmFeatureKind::Relation => "Relation",
        };
        text.push_str(&format!(
            "{{\"site_id\":\"SiteId:{}\",\"source_id\":\"{}\",\"source_vintage\":\"{}\",\"feature\":\"{}\",\"osm_id\":{},\"latitude_e7\":{},\"longitude_e7\":{}}}\n",
            site.as_u64(), geometry.source.as_str(), geometry.source_vintage.as_str(), feature,
            geometry.osm_id, geometry.latitude_e7, geometry.longitude_e7,
        ));
        if text.len() > MAX_CONTENT_BYTES {
            return Err(invalid());
        }
    }
    Ok(text.into_bytes())
}

pub(super) fn decode_odbl(bytes: &[u8]) -> Result<Vec<(SiteId, OdblGeom)>, AssetbaseError> {
    let text = bounded_text(bytes)?;
    let mut rows = Vec::new();
    for line in text.lines() {
        if rows.len() == MAX_SITES || line.len() > MAX_RECORD_BYTES {
            return Err(invalid());
        }
        let object = flat_object(line)?;
        if object.len() != 7 {
            return Err(invalid());
        }
        let feature = match string_field(&object, "feature")? {
            "Node" => OsmFeatureKind::Node,
            "Way" => OsmFeatureKind::Way,
            "Relation" => OsmFeatureKind::Relation,
            _ => return Err(invalid()),
        };
        rows.push((
            parse_site(string_field(&object, "site_id")?)?,
            OdblGeom {
                source: source_id(string_field(&object, "source_id")?)?,
                source_vintage: vintage_ref(string_field(&object, "source_vintage")?)?,
                feature,
                osm_id: number_field(&object, "osm_id")?,
                latitude_e7: number_field(&object, "latitude_e7")?,
                longitude_e7: number_field(&object, "longitude_e7")?,
            },
        ));
    }
    Ok(rows)
}

pub(super) fn encode_manifest(manifest: &ArtifactManifest) -> Vec<u8> {
    let mut contract = Vec::new();
    manifest.contract.encode_canonical(&mut contract);
    let core = manifest
        .core
        .map(|digest| format!("\"{}\"", digest.to_hex()))
        .unwrap_or_else(|| "null".to_owned());
    let lane = if manifest.core.is_some() {
        LicenceLane::OdblT1Sa
    } else {
        LicenceLane::CoreT0T1
    };
    format!(
        "{{\"format\":\"{}\",\"version\":1,\"lane\":\"{}\",\"content_blake3\":\"{}\",\"catalog_blake3\":\"{}\",\"core_blake3\":{},\"row_count\":{},\"producer\":\"{}\",\"contract\":\"{}\"}}\n",
        manifest.format, lane.as_str(), manifest.content.to_hex(), manifest.catalog.to_hex(),
        core, manifest.count, manifest.contract.producer.to_hex(), hex_bytes(&contract),
    ).into_bytes()
}

/// Only producer metadata is extracted. All other metadata, including the full canonical
/// CrossingContract bytes, is re-derived and compared byte-for-byte after parsing the records.
pub(super) fn verify_manifest(
    bytes: &[u8],
    expected: Digest32,
    content: &[u8],
    catalog: &AssetbaseCatalog,
    core: Option<Digest32>,
    format: &str,
) -> Result<Digest32, AssetbaseError> {
    if bytes.len() > MAX_MANIFEST_BYTES || content.len() > MAX_CONTENT_BYTES {
        return Err(invalid());
    }
    if Digest32::blake3(bytes) != expected {
        return Err(digest_mismatch());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let object = flat_object(text.strip_suffix('\n').ok_or_else(invalid)?)?;
    if object.len() != 9
        || string_field(&object, "format")? != format
        || number_field::<u32>(&object, "version")? != 1
    {
        return Err(invalid());
    }
    let lane = if core.is_some() {
        LicenceLane::OdblT1Sa
    } else {
        LicenceLane::CoreT0T1
    };
    if string_field(&object, "lane")? != lane.as_str() {
        return Err(AssetbaseError::new(265, "assetbase manifest lane mismatch"));
    }
    if parse_digest(string_field(&object, "content_blake3")?)? != Digest32::blake3(content)
        || parse_digest(string_field(&object, "catalog_blake3")?)? != catalog.digest()
    {
        return Err(digest_mismatch());
    }
    match core {
        Some(core) if parse_digest(string_field(&object, "core_blake3")?)? != core => {
            return Err(digest_mismatch());
        }
        None if object.get("core_blake3") != Some(&"null") => return Err(invalid()),
        _ => {}
    }
    let count = number_field::<usize>(&object, "row_count")?;
    if count == 0 || count > MAX_SITES {
        return Err(invalid());
    }
    let contract = string_field(&object, "contract")?;
    if contract.len() % 2 != 0
        || !contract
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(invalid());
    }
    parse_digest(string_field(&object, "producer")?)
}

/// The wire vocabulary contains only simple ASCII tokens, hex digests, and exact integers.
/// Escapes, nested JSON, whitespace, duplicate keys, and ambiguous number spellings are refused.
fn flat_object(text: &str) -> Result<BTreeMap<&str, &str>, AssetbaseError> {
    let body = text
        .strip_prefix('{')
        .and_then(|text| text.strip_suffix('}'))
        .ok_or_else(invalid)?;
    let mut result = BTreeMap::new();
    for part in body.split(',') {
        if result.len() == 16 {
            return Err(invalid());
        }
        let (key, value) = part.split_once(':').ok_or_else(invalid)?;
        let key = quoted(key)?;
        if !key
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(invalid());
        }
        if value.is_empty() || result.insert(key, value).is_some() {
            return Err(invalid());
        }
    }
    Ok(result)
}

fn quoted(text: &str) -> Result<&str, AssetbaseError> {
    let value = text
        .strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'))
        .ok_or_else(invalid)?;
    if !value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte))
    {
        return Err(invalid());
    }
    Ok(value)
}

fn string_field<'a>(
    object: &BTreeMap<&str, &'a str>,
    name: &str,
) -> Result<&'a str, AssetbaseError> {
    quoted(object.get(name).ok_or_else(invalid)?)
}

fn number_field<T: std::str::FromStr + ToString>(
    object: &BTreeMap<&str, &str>,
    name: &str,
) -> Result<T, AssetbaseError> {
    let text = *object.get(name).ok_or_else(invalid)?;
    let value = text.parse::<T>().map_err(|_| invalid())?;
    if value.to_string() != text {
        return Err(invalid());
    }
    Ok(value)
}

pub(super) fn parse_digest(text: &str) -> Result<Digest32, AssetbaseError> {
    let digest = Digest32::from_hex(text).map_err(|_| invalid())?;
    if digest.to_hex() != text {
        return Err(invalid());
    }
    Ok(digest)
}

fn parse_claim(text: &str) -> Result<ClaimId, AssetbaseError> {
    Ok(ClaimId::from_digest(parse_digest(text)?))
}

fn parse_site(text: &str) -> Result<SiteId, AssetbaseError> {
    let text = text
        .strip_prefix("SiteId:")
        .ok_or_else(|| AssetbaseError::new(254, "site join key is not opaque"))?;
    let raw = text.parse::<u64>().map_err(|_| invalid())?;
    if raw.to_string() != text {
        return Err(invalid());
    }
    Ok(SiteId::mint(raw))
}

fn source_id(text: &str) -> Result<SourceId, AssetbaseError> {
    validate_token(text)?;
    SourceId::mint(text).map_err(|_| invalid())
}

fn vintage_ref(text: &str) -> Result<VintageRef, AssetbaseError> {
    validate_token(text)?;
    VintageRef::mint(text).map_err(|_| invalid())
}

pub(super) fn bounded_text(bytes: &[u8]) -> Result<&str, AssetbaseError> {
    if bytes.is_empty()
        || bytes.len() > MAX_CONTENT_BYTES
        || bytes.last() != Some(&b'\n')
        || bytes.contains(&0)
        || bytes.contains(&b'\r')
    {
        return Err(invalid());
    }
    std::str::from_utf8(bytes).map_err(|_| invalid())
}

fn hex_bytes(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(HEX[usize::from(byte >> 4)]));
        text.push(char::from(HEX[usize::from(byte & 15)]));
    }
    text
}
