//! Golden verification suite `golden:l-01-blake3` (plan §30.7, BD-012).
//!
//! Verifies:
//! 1. Official BLAKE3 test vectors (empty, 1, 64, 1023, 1024, 1025, 2048, 4097 bytes)
//!    match byte-for-byte in `fdcare_core::lift::hash::hash_bytes`, streaming `Blake3`,
//!    and `fdcare_core::ids::Digest32::blake3`.
//! 2. Official BLAKE3 `derive_key` vectors match byte-for-byte in `hash_domain` and
//!    streaming `DomainHasher`.
//! 3. Lifted file `crates/fdcare-core/src/lift/hash.rs` carries its E028 provenance
//!    header (origin repo, path, 40-char rev, git blob id, stack row, rider licence).
//! 4. `registries/lifts.toml` (`FMT-LIFT-1`, App. H.16) carries the authoritative `L-01`
//!    row matching `L01_META` (`rev`, `paths`, `blob_ids`, `excluded`, `lines`, `target`,
//!    `golden`).
//! 5. `crates/fs-blake3/src/identity.rs` (6,498 lines) is NOT lifted and no active
//!    `pub mod identity;` declaration exists in `hash.rs`.

use std::path::Path;

use fdcare_core::ids::Digest32;
use fdcare_core::lift::hash::{Blake3, ContentHash, DomainHasher, hash_bytes, hash_domain};
use fdcare_core::lift::{L01_META, L01_SOURCE_TEXT};
use fdcare_core::registry::{Milestone, TomlValue, load_lifts, parse_toml};

fn official_pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251) as u8).collect()
}

#[test]
fn golden_l01_blake3_official_vectors_byte_exact() {
    // Official BLAKE3 test vectors (input bytes `i % 251`), independently checked against `b3sum`.
    let vectors: &[(usize, &str)] = &[
        (
            0,
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
        ),
        (
            1,
            "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213",
        ),
        (
            64,
            "4eed7141ea4a5cd4b788606bd23f46e212af9cacebacdc7d1f4c6dc7f2511b98",
        ),
        (
            1023,
            "10108970eeda3eb932baac1428c7a2163b0e924c9a9e25b35bba72b28f70bd11",
        ),
        (
            1024,
            "42214739f095a406f3fc83deb889744ac00df831c10daa55189b5d121c855af7",
        ),
        (
            1025,
            "d00278ae47eb27b34faecf67b4fe263f82d5412916c1ffd97c8cb7fb814b8444",
        ),
        (
            2048,
            "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a",
        ),
        (
            4097,
            "9b4052b38f1c5fc8b1f9ff7ac7b27cd242487b3d890d15c96a1c25b8aa0fb995",
        ),
    ];

    for &(len, expected_hex) in vectors {
        let input = official_pattern(len);
        let expected_digest = Digest32::from_hex(expected_hex)
            .unwrap_or_else(|e| panic!("bad golden hex for len={len}: {e}"));
        let expected_content = ContentHash::from_hex(expected_hex)
            .unwrap_or_else(|| panic!("bad ContentHash hex for len={len}"));

        // One-shot lifted `hash_bytes`
        let got_lifted = hash_bytes(&input);
        assert_eq!(got_lifted, expected_content, "hash_bytes len={len}");
        assert_eq!(got_lifted.to_hex(), expected_hex, "hash_bytes hex len={len}");

        // Delegated `Digest32::blake3`
        let got_digest = Digest32::blake3(&input);
        assert_eq!(got_digest, expected_digest, "Digest32::blake3 len={len}");
        assert_eq!(
            got_digest.as_bytes(),
            got_lifted.as_bytes(),
            "Digest32 vs L-01 parity len={len}"
        );

        // Streaming `Blake3` with chunk/block-boundary splits
        let mut streamed = Blake3::new();
        for chunk in input.chunks(137) {
            streamed.update(chunk);
        }
        assert_eq!(
            streamed.finalize(),
            expected_content,
            "streaming Blake3 len={len}"
        );
    }
}

#[test]
fn golden_l01_blake3_derive_key_official_vectors() {
    const CTX: &str = "BLAKE3 2019-12-27 16:29:52 test vectors context";
    let vectors: &[(usize, &str)] = &[
        (
            0,
            "2cc39783c223154fea8dfb7c1b1660f2ac2dcbd1c1de8277b0b0dd39b7e50d7d",
        ),
        (
            64,
            "a5c4a7053fa86b64746d4bb688d06ad1f02a18fce9afd3e818fefaa7126bf73e",
        ),
        (
            1024,
            "7356cd7720d5b66b6d0697eb3177d9f8d73a4a5c5e968896eb6a689684302706",
        ),
        (
            1025,
            "effaa245f065fbf82ac186839a249707c3bddf6d3fdda22d1b95a3c970379bcb",
        ),
        (
            4097,
            "aca51029626b55fda7117b42a7c211f8c6e9ba4fe5b7a8ca922f34299500ead8",
        ),
    ];

    for &(len, expected_hex) in vectors {
        let input = official_pattern(len);
        assert_eq!(
            hash_domain(CTX, &input).to_hex(),
            expected_hex,
            "hash_domain len={len}"
        );
        let mut hasher = DomainHasher::new(CTX);
        for chunk in input.chunks(97) {
            hasher.update(chunk);
        }
        assert_eq!(
            hasher.finalize().to_hex(),
            expected_hex,
            "DomainHasher len={len}"
        );
    }
}

#[test]
fn golden_l01_provenance_header_and_lifts_row_and_identity_excluded() {
    // 1. E028 provenance header at top of lifted file
    let header_lines: Vec<&str> = L01_SOURCE_TEXT.lines().take(6).collect();
    let header = header_lines.join("\n");
    assert!(
        header.contains("Provenance: frankensim crates/fs-blake3/src/lib.rs"),
        "missing E028 origin header"
    );
    assert!(
        header.contains("09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23"),
        "missing full 40-char origin commit rev (P-9)"
    );
    assert!(
        header.contains("5cf0614a86d6ec7cf17a43b0e345ef74a6575a50"),
        "missing origin git blob id"
    );
    assert!(
        header.contains("FD-FSIM-LIFT") && header.contains("L-01"),
        "missing stack row or lift id in E028 header"
    );
    assert!(
        header.contains("MIT-with-OpenAI-Anthropic-Rider"),
        "missing rider licence note in E028 header"
    );
    assert!(
        header.contains("identity.rs"),
        "missing Left out note for identity.rs in E028 header"
    );

    // 2. Lift metadata & authoritative `registries/lifts.toml` `[[lift]]` L-01 row
    assert_eq!(L01_META.id, "L-01");
    assert_eq!(L01_META.origin, "frankensim");
    assert_eq!(L01_META.rev.len(), 40);
    assert_eq!(L01_META.lines, 806);
    assert_eq!(L01_META.paths, &["crates/fs-blake3/src/lib.rs"]);
    assert_eq!(
        L01_META.blob_ids,
        &["5cf0614a86d6ec7cf17a43b0e345ef74a6575a50"]
    );
    assert_eq!(L01_META.target, "fdcare-core::lift::hash");
    assert_eq!(
        L01_META.excluded_paths,
        &["crates/fs-blake3/src/identity.rs"]
    );

    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let lifts_toml_path = manifest_dir
        .join("..")
        .join("..")
        .join("registries")
        .join("lifts.toml");
    let body = std::fs::read_to_string(&lifts_toml_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", lifts_toml_path.display()));
    let doc = parse_toml(&body).expect("registries/lifts.toml must parse cleanly");
    let (lifts, _) = load_lifts(&doc, Milestone::M0).expect("load_lifts M0 must succeed");
    let l01 = lifts
        .iter()
        .find(|row| row.id == "L-01")
        .expect("registries/lifts.toml must contain L-01 row");
    assert_eq!(l01.origin, L01_META.origin);
    assert_eq!(l01.rev, L01_META.rev);
    assert_eq!(l01.paths, vec!["crates/fs-blake3/src/lib.rs".to_string()]);
    assert_eq!(l01.lines, L01_META.lines);
    assert_eq!(l01.target, L01_META.target);
    assert_eq!(l01.golden, L01_META.golden);

    let raw_l01_tbl = doc
        .get("lift")
        .and_then(TomlValue::as_array)
        .and_then(|arr| {
            arr.iter()
                .filter_map(TomlValue::as_table)
                .find(|t| t.get("id").and_then(TomlValue::as_str) == Some("L-01"))
        })
        .expect("raw L-01 [[lift]] table must exist");
    let blob_ids: Vec<&str> = raw_l01_tbl
        .get("blob_ids")
        .and_then(TomlValue::as_array)
        .expect("L-01 must declare blob_ids")
        .iter()
        .filter_map(TomlValue::as_str)
        .collect();
    assert_eq!(blob_ids, L01_META.blob_ids);
    let excluded: Vec<&str> = raw_l01_tbl
        .get("excluded")
        .and_then(TomlValue::as_array)
        .expect("L-01 must declare excluded identity.rs")
        .iter()
        .filter_map(TomlValue::as_str)
        .collect();
    assert_eq!(excluded, L01_META.excluded_paths);

    // 3. `identity.rs` (6,498 lines) MUST NOT be lifted
    assert!(
        !manifest_dir.join("src/lift/identity.rs").exists(),
        "identity.rs must not be lifted"
    );
    assert!(
        !manifest_dir.join("src/lift/hash/identity.rs").exists(),
        "identity.rs must not be lifted under lift/hash/"
    );
    assert!(
        !L01_SOURCE_TEXT
            .lines()
            .any(|line| line.trim() == "pub mod identity;"),
        "active `pub mod identity;` must not remain in lift/hash.rs"
    );
}
