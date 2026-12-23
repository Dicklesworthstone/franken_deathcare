//! The source manifest of a filing page that an operator saved by hand (BD-040, `edgar-snapshot`).
//!
//! EDGAR's archive turns away automated clients that do not declare an organization. A person can save
//! the page instead, as "HTML only": a browser's complete page is rewritten and is not what was filed.
//! The manifest says that the bytes were handed in. It claims no download, no address and no witness, so
//! `edgar-locate` has to be told the address. Its time is the one it was made at, which is no earlier than
//! the page was saved.

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::ManifestVersion;
use fdcare_core::rights::{
    AccessState, FreshnessState, InputRole, LicenceLane, LineageNode, OdblClass, SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant};

use crate::snapshot::{CaptureStatus, SnapshotRefusal, SourceManifest};

use super::reproduce::{MAX_FILING_BYTES, MAX_TERMS_BYTES};
use super::{MICROS_PER_DAY, invalid, manifest_profile};

/// The manifest of `page`, a filing of source `source_id`, under the `terms` that were read for it.
pub fn saved_page(
    source_id: &str,
    page: &[u8],
    terms: &[u8],
    seen: DcInstant,
) -> Result<SourceManifest, SnapshotRefusal> {
    if page.is_empty()
        || page.len() > MAX_FILING_BYTES
        || terms.is_empty()
        || terms.len() > MAX_TERMS_BYTES
    {
        return Err(invalid("a saved page or its terms are empty or too long"));
    }
    let day = CivilDate::from_unix_days(seen.as_micros().div_euclid(MICROS_PER_DAY))
        .map_err(|_| invalid("the capture time is outside the date range"))?;
    let content = Digest32::blake3(page);
    let read = Digest32::blake3(terms);
    let lineage = LineageNode {
        inputs: vec![
            (content, InputRole::ValueSource),
            (read, InputRole::Selection),
        ],
        transform: Digest32::blake3(b"fdcare:edgar-saved-page:v1\0"),
        odbl: OdblClass::NotDerived,
    };
    let manifest = SourceManifest {
        wire_version: ManifestVersion::V2,
        resolver: None,
        source_id: source_id.to_owned(),
        tape_lane: "issuer-kpi-sci-carriage".to_owned(),
        domain: "public-operators".to_owned(),
        lane: LicenceLane::CoreT0T1,
        pull_date_utc: day,
        fetched: seen,
        data_vintage: format!("saved-{day}"),
        pop_vintage: None,
        cas_blake3: content,
        content_sha256: Sha256::digest(page),
        terms_sha256: Sha256::digest(terms),
        rights: SourceRights::public_core(lineage.digest(), read),
        edition: None,
        access: AccessState::BulkDownload,
        acquisition: None,
        pii_stripped_attestation: Some(Digest32::blake3(
            format!("fdcare:pii-scrub-ok:v1:{source_id}:{content}").as_bytes(),
        )),
        freshness: FreshnessState::Current,
        capture_status: CaptureStatus::OperatorProvided {
            byte_len: page.len() as u64,
        },
    };
    // What the readers ask of any filing: one of the two issuers, and no personal data in the page.
    manifest_profile(&manifest, page, day)?;
    Ok(manifest)
}
