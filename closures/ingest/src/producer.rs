//! Build-bound producer provenance for snapshot crossings.
//!
//! This is an input fingerprint, not an independently verified binary or admission receipt.
//! Admission must compare it to the independently admitted expected value.

use fdcare_core::ids::Digest32;

use crate::snapshot::{CrossingManifest, SnapshotRefusal};

/// Fingerprint embedded by `build.rs`, never recomputed from mutable files at runtime.
#[must_use]
pub fn closure_digest() -> Digest32 {
    Digest32::from_hex(env!("FDCARE_INGEST_CLOSURE_DIGEST"))
        .expect("build script emits a complete BLAKE3 digest")
}

/// Check a crossing against an independently selected expected producer.
/// Decoding an archived crossing remains separate from admitting it at a current build.
pub fn verify_producer(
    crossing: &CrossingManifest,
    expected: Digest32,
) -> Result<(), SnapshotRefusal> {
    if crossing.contract.producer != expected {
        return Err(SnapshotRefusal {
            code: "FDCARE-REF-514",
            code_num: 514,
            name: "AirlockDigestMismatch",
            exit_code: 8,
            fix: "rebuild at the pin",
            source_id: None,
            detail: format!(
                "crossing producer {} differs from expected closure {}",
                crossing.contract.producer.to_hex(),
                expected.to_hex()
            ),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::rights::VerificationStatus;

    #[test]
    fn matching_build_producer_passes_and_swapped_producer_refuses_514() {
        let crossing =
            CrossingManifest::build(Vec::new(), closure_digest(), VerificationStatus::Compiled);
        verify_producer(&crossing, closure_digest()).unwrap();
        let error = verify_producer(&crossing, Digest32::blake3(b"different-build")).unwrap_err();
        assert_eq!((error.code_num, error.exit_code), (514, 8));
    }

    #[test]
    fn historical_crossing_can_be_decoded_without_admitting_its_producer() {
        let original = CrossingManifest::build(
            Vec::new(),
            Digest32::blake3(b"archived-build"),
            VerificationStatus::Compiled,
        );
        let decoded = CrossingManifest::from_jsonl(&original.to_canonical_jsonl()).unwrap();
        assert_eq!(original, decoded);
        assert_eq!(
            verify_producer(&decoded, closure_digest())
                .unwrap_err()
                .code_num,
            514
        );
        verify_producer(&decoded, original.contract.producer).unwrap();
    }
}
