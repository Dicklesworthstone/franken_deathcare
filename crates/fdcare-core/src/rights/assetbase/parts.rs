//! A vintage too large for one artifact, as the list of its parts.
//!
//! A list is a core artifact like any other, with the same manifest in the same two files. Only its
//! content differs: in place of site rows it names its parts, each an ordinary artifact within the
//! ordinary bounds, in ascending and disjoint ranges of site ids. So no bound grows with the atlas,
//! the list's digest pins everything under it, and no row is exposed before every part is verified.

use super::*;

/// The most parts one vintage can have.
pub const MAX_PARTS: usize = 16;
pub const PARTS_HEADER: &str = "part_manifest,site_rows";

/// One sealed artifact of a vintage in parts. Its sites stand in the list's [`AssetbaseCore::sites`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorePart {
    manifest: ArtifactManifest,
    content: Vec<u8>,
}

impl CorePart {
    #[must_use]
    pub fn digest(&self) -> Digest32 {
        Digest32::blake3(&self.manifest_bytes())
    }

    #[must_use]
    pub fn manifest_bytes(&self) -> Vec<u8> {
        codec::encode_manifest(&self.manifest)
    }

    #[must_use]
    pub fn content(&self) -> &[u8] {
        &self.content
    }

    #[must_use]
    pub fn provenance(&self) -> &ArtifactProvenance {
        &self.manifest.provenance
    }

    /// How many of the list's sites, in order, this part holds.
    #[must_use]
    pub fn site_count(&self) -> usize {
        self.manifest.count
    }
}

impl AssetbaseCore {
    /// One artifact when the sites fit its bounds, otherwise as few parts as hold them.
    pub fn build_vintage(
        sites: Vec<CoreSiteRecord>,
        catalog: &AssetbaseCatalog,
        producer: Digest32,
    ) -> Result<Self, AssetbaseError> {
        Self::split(sites, catalog, producer, MAX_SITES, MAX_CONTENT_BYTES)
    }

    pub(super) fn split(
        mut sites: Vec<CoreSiteRecord>,
        catalog: &AssetbaseCatalog,
        producer: Digest32,
        most_sites: usize,
        most_bytes: usize,
    ) -> Result<Self, AssetbaseError> {
        sites.sort_by_key(|site| site.id);
        ascending(&sites)?;
        let mut chunks: Vec<Vec<CoreSiteRecord>> = Vec::new();
        let mut used = 0;
        let mut row = String::new();
        for site in sites {
            row.clear();
            codec::encode_site(&mut row, &site, catalog)?;
            let room = chunks.last().is_some_and(|chunk| chunk.len() < most_sites)
                && used + row.len() <= most_bytes;
            if !room {
                if chunks.len() == MAX_PARTS {
                    return Err(invalid());
                }
                chunks.push(Vec::new());
                used = CORE_HEADER.len() + 1;
            }
            used += row.len();
            chunks.last_mut().ok_or_else(invalid)?.push(site);
        }
        let mut parts = chunks
            .into_iter()
            .map(|sites| Self::build(sites, catalog, producer))
            .collect::<Result<Vec<_>, _>>()?;
        if parts.len() == 1 {
            Ok(parts.remove(0))
        } else {
            Self::join(parts, catalog)
        }
    }

    /// Seal the list of a vintage's parts, given in ascending order of their sites.
    pub fn join(parts: Vec<Self>, catalog: &AssetbaseCatalog) -> Result<Self, AssetbaseError> {
        if !(2..=MAX_PARTS).contains(&parts.len())
            || parts.iter().any(|part| !part.parts.is_empty())
        {
            return Err(invalid());
        }
        let producer = parts[0].manifest.contract.producer;
        let mut text = format!("{PARTS_HEADER}\n");
        let mut sites = Vec::new();
        let mut held = Vec::with_capacity(parts.len());
        for part in parts {
            if part.manifest.catalog != catalog.digest() {
                return Err(AssetbaseError::new(
                    252,
                    "the parts of an atlas come from different source vintages",
                ));
            }
            if part.manifest.contract.producer != producer {
                return Err(AssetbaseError::new(
                    514,
                    "the parts of an atlas come from different builds",
                ));
            }
            text.push_str(&format!(
                "{},{}\n",
                part.digest().to_hex(),
                part.sites.len()
            ));
            sites.extend(part.sites);
            held.push(CorePart {
                manifest: part.manifest,
                content: part.content,
            });
        }
        ascending(&sites)?;
        let used: BTreeSet<&SourceId> = sites
            .iter()
            .flat_map(|site| {
                std::iter::once(&site.source)
                    .chain(site.attrs.values().map(|reference| &reference.source))
            })
            .collect();
        let content = text.into_bytes();
        let manifest = make_manifest(
            CORE_FORMAT,
            &content,
            catalog,
            None,
            held.len(),
            producer,
            used.into_iter().cloned().collect(),
        )?;
        Ok(Self {
            manifest,
            sites,
            content,
            parts: held,
        })
    }

    /// The parts of a vintage in parts; none when the artifact holds its sites itself.
    #[must_use]
    pub fn parts(&self) -> &[CorePart] {
        &self.parts
    }

    /// The parts a list names, in order. They are still unread.
    pub fn listed_parts(
        manifest: &[u8],
        expected_manifest: Digest32,
        content: &[u8],
        catalog: &AssetbaseCatalog,
    ) -> Result<Vec<Digest32>, AssetbaseError> {
        codec::verify_manifest(
            manifest,
            expected_manifest,
            content,
            catalog,
            None,
            CORE_FORMAT,
        )?;
        let mut lines = codec::bounded_text(content)?.lines();
        if lines.next() != Some(PARTS_HEADER) {
            return Err(invalid());
        }
        let mut parts = Vec::new();
        for line in lines {
            let (part, rows) = line.split_once(',').ok_or_else(invalid)?;
            let part = codec::parse_digest(part)?;
            let count: usize = rows.parse().map_err(|_| invalid())?;
            if count.to_string() != rows
                || !(1..=MAX_SITES).contains(&count)
                || parts.len() == MAX_PARTS
                || parts.contains(&part)
            {
                return Err(invalid());
            }
            parts.push(part);
        }
        if parts.len() < 2 {
            return Err(invalid());
        }
        Ok(parts)
    }

    /// Open an artifact and every part it lists. `fetch` returns the manifest and the content stored
    /// under a digest; it is trusted for nothing, and its own errors pass through.
    pub fn open_with<E: From<AssetbaseError>>(
        expected_manifest: Digest32,
        catalog: &AssetbaseCatalog,
        mut fetch: impl FnMut(Digest32) -> Result<(Vec<u8>, Vec<u8>), E>,
    ) -> Result<Self, E> {
        let (manifest, content) = fetch(expected_manifest)?;
        if !content.starts_with(PARTS_HEADER.as_bytes()) {
            return Self::open(&manifest, expected_manifest, &content, catalog).map_err(E::from);
        }
        let mut parts = Vec::new();
        for part in Self::listed_parts(&manifest, expected_manifest, &content, catalog)? {
            let (manifest, content) = fetch(part)?;
            parts.push(Self::open(&manifest, part, &content, catalog)?);
        }
        let core = Self::join(parts, catalog)?;
        if core.manifest_bytes() != manifest || core.content != content {
            return Err(invalid().into());
        }
        Ok(core)
    }
}

fn ascending(sites: &[CoreSiteRecord]) -> Result<(), AssetbaseError> {
    if sites.is_sorted_by(|a, b| a.id < b.id) {
        return Ok(());
    }
    let mut seen = BTreeSet::new();
    Err(if sites.iter().all(|site| seen.insert(site.id)) {
        AssetbaseError::new(251, "the parts of an atlas overlap or are out of order")
    } else {
        AssetbaseError::new(701, "duplicate site identity requires a recorded merge")
    })
}
