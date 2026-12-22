//! A suppressed cohort count crosses the synthetic decedent codec with its whole interval `[0, 9]`
//! (`INV-SUP-2`), while the ordinary count stored beside it may hold any ordered interval.
//!
//! Every altered count is tried twice: in a record before it is encoded, and in the bytes of a sound
//! record, where the test finds the count by reading the frame around it.

#![forbid(unsafe_code)]

use std::ops::Range;

use fdcare_core::count::{CountCell, CountLane};
use fdcare_core::ids::{
    AnchorRef, CaseId, OccurrenceId, OriginId, RemainsUnitId, SiteId, TagDigest, TenantDecedentKey,
    TenantPartyKey,
};
use fdcare_sealer::decedent_gen::{
    DecedentGenConfig, DecedentGenRefusal, FMT_SYNDEC_MAGIC, FMT_SYNDEC_VERSION,
    NoopDecedentTraceSink, SyntheticDecedentGenerator, SyntheticDecedentRecord, audit_record,
    derive_seed_bytes,
};

const WHOLE: (u64, u64) = (0, 9);

/// A generated record whose two counts are the same withheld interval.
fn record() -> SyntheticDecedentRecord {
    let config = DecedentGenConfig {
        world_seed: derive_seed_bytes(b"COHORT-CROSSING-WORLD-SEED\0", 123),
        tenant_salt: derive_seed_bytes(b"COHORT-CROSSING-TENANT-SALT\0", 123),
        world_secret: derive_seed_bytes(b"COHORT-CROSSING-WORLD-SECRET\0", 123),
        replicate: 0,
        world_anchor: AnchorRef::from_canonical_anchor_bytes(b"FDAN-COHORT-CROSSING-V1"),
        site_pool: vec![SiteId::mint(10)],
        origin_pool: vec![OriginId::mint(100)],
        max_units_per_decedent: 2,
    };
    let mut record = SyntheticDecedentGenerator::new(config)
        .and_then(|generator| generator.generate_one(0, &mut NoopDecedentTraceSink))
        .expect("a synthetic record")
        .into_agent_record();
    record.cohort_cell_count = CountCell::wonder_suppressed();
    record.remains_unit_count = CountCell::wonder_suppressed();
    record
}

/// Where the ordinary and the cohort count lie in an encoded record. Anything wrong with the frame,
/// or left over behind it, is an error here, so it is never taken for a refused count.
fn counts(encoded: &[u8]) -> Result<[Range<usize>; 2], String> {
    fn after<T, E: std::fmt::Display>(read: Result<(T, &[u8]), E>) -> Result<&[u8], String> {
        read.map(|(_, rest)| rest).map_err(|e| e.to_string())
    }
    let rest = encoded
        .strip_prefix(&FMT_SYNDEC_MAGIC)
        .and_then(|rest| rest.strip_prefix(&FMT_SYNDEC_VERSION.to_le_bytes()))
        .ok_or("not a record of this version")?;
    let rest = after(TenantDecedentKey::decode_canonical(rest))?;
    let rest = after(TenantPartyKey::decode_canonical(rest))?;
    let rest = after(CaseId::decode_canonical(rest))?;
    let rest = after(RemainsUnitId::decode_canonical(rest))?;
    let rest = after(TagDigest::decode_canonical(rest))?;
    let rest = after(SiteId::decode_canonical(rest))?;
    let rest = after(OriginId::decode_canonical(rest))?;
    let rest = after(OccurrenceId::decode_canonical(rest))?;
    let ordinary = after(AnchorRef::decode_canonical(rest))?;
    let cohort = after(CountCell::decode_canonical(ordinary))?;
    let end = after(CountCell::decode_canonical(cohort))?;
    if !end.is_empty() {
        return Err("bytes behind the record".into());
    }
    let at = |rest: &[u8]| encoded.len() - rest.len();
    Ok([at(ordinary)..at(cohort), at(cohort)..encoded.len()])
}

/// The bytes of a suppressed count, also of one no encoder would write.
fn suppressed(lo: u64, hi: u64) -> Vec<u8> {
    let mut cell = CountCell::wonder_suppressed()
        .to_canonical_bytes()
        .expect("a sound cell");
    let bounds = cell.len() - 16;
    cell[bounds..bounds + 8].copy_from_slice(&lo.to_le_bytes());
    cell[bounds + 8..].copy_from_slice(&hi.to_le_bytes());
    cell
}

fn with(encoded: &[u8], at: &Range<usize>, cell: &[u8]) -> Vec<u8> {
    [&encoded[..at.start], cell, &encoded[at.end..]].concat()
}

/// The sealer's own error for a bad count: `248`, exit 3, naming the field.
fn refuses<T: std::fmt::Debug>(read: Result<T, DecedentGenRefusal>, field: &str) {
    let refusal = read.expect_err("a bad count was accepted");
    assert_eq!((refusal.code(), refusal.exit_code()), (248, 3));
    let DecedentGenRefusal::InvalidInput { detail } = refusal else {
        panic!("another refusal: {refusal:?}");
    };
    assert!(detail.contains(field), "{detail}");
}

#[test]
fn a_cohort_interval_is_whole_or_refused_and_the_count_beside_it_is_free() {
    let sound = record();
    let encoded = sound.to_canonical_bytes().expect("a sound record");
    assert_eq!(
        SyntheticDecedentRecord::decode_canonical(&encoded),
        Ok(sound)
    );
    let [ordinary, cohort] = counts(&encoded).expect("a sound frame");

    let inside = (0..=9).flat_map(|lo| (lo..=9).map(move |hi| (lo, hi)));
    let outside = [(0, 10), (0, u64::MAX), (9, 10), (9, 0), (1, 0)];
    let mut tried = 0;
    for (lo, hi) in inside.chain(outside).filter(|bounds| *bounds != WHOLE) {
        tried += 1;
        let cell = suppressed(lo, hi);

        // The count alone refuses for the reason that matters; the record names the field.
        let inner = CountCell::from_canonical_bytes_for_lane(&cell, CountLane::Wonder)
            .expect_err("a narrowed or widened raw interval");
        assert_eq!(
            (inner.refusal_code(), inner.exit_code()),
            (Some(255), Some(7))
        );
        let mut altered = sound;
        altered.cohort_cell_count = CountCell::Suppressed { lo, hi };
        refuses(altered.to_canonical_bytes(), "cohort_cell_count");
        refuses(
            audit_record(&altered.to_auditable_record()),
            "cohort_cell_count",
        );
        let bytes = with(&encoded, &cohort, &cell);
        refuses(
            SyntheticDecedentRecord::decode_canonical(&bytes),
            "cohort_cell_count",
        );

        // The same bounds in the ordinary count are a lawful sum, unless they are the wrong way round.
        let mut altered = sound;
        altered.remains_unit_count = CountCell::Suppressed { lo, hi };
        let bytes = with(&encoded, &ordinary, &cell);
        if lo <= hi {
            assert_eq!(altered.to_canonical_bytes().as_ref(), Ok(&bytes));
            assert_eq!(audit_record(&altered.to_auditable_record()), Ok(()));
            assert_eq!(
                SyntheticDecedentRecord::decode_canonical(&bytes),
                Ok(altered)
            );
        } else {
            refuses(altered.to_canonical_bytes(), "remains_unit_count");
            refuses(
                SyntheticDecedentRecord::decode_canonical(&bytes),
                "remains_unit_count",
            );
        }
    }
    assert_eq!(tried, 54 + outside.len());
}

#[test]
fn a_broken_frame_is_not_taken_for_a_refused_count() {
    let encoded = record().to_canonical_bytes().expect("a sound record");
    let [_, cohort] = counts(&encoded).expect("a sound frame");
    let narrowed = with(&encoded, &cohort, &suppressed(1, 9));
    assert_eq!(counts(&narrowed).expect("still a sound frame")[1], cohort);

    for whole in [&encoded, &narrowed] {
        for len in 0..whole.len() {
            assert!(counts(&whole[..len]).is_err(), "cut to {len} bytes");
        }
        let mut longer = whole.clone();
        longer.push(0);
        assert!(counts(&longer).is_err());
        // The magic, the record's version, and the version of the cohort count's own frame.
        for (at, value) in [(0, b'X'), (4, 2), (cohort.start + 4, 2)] {
            let mut other = whole.clone();
            other[at] = value;
            assert!(counts(&other).is_err(), "byte {at} changed");
            assert!(SyntheticDecedentRecord::decode_canonical(&other).is_err());
        }
    }
}

#[test]
fn zero_withheld_missing_and_released_counts_stay_what_they_were() {
    let cells = [
        CountCell::observed(0),
        CountCell::wonder_suppressed(),
        CountCell::MissingShutdown,
        CountCell::observed(10),
    ];
    let mut encodings = Vec::new();
    for cell in cells {
        let mut sound = record();
        sound.cohort_cell_count = cell;
        let encoded = sound.to_canonical_bytes().expect("a lawful cohort count");
        let back = SyntheticDecedentRecord::decode_canonical(&encoded).expect("the same record");
        assert_eq!(back.cohort_cell_count, cell);
        assert_eq!(back.to_canonical_bytes().as_ref(), Ok(&encoded));
        assert!(!encodings.contains(&encoded), "{cell:?} reads as another");
        encodings.push(encoded);
    }

    // A total over withheld cells widens. It may stand as an ordinary count, never as a raw cell.
    let withheld = CountCell::wonder_suppressed();
    let total = CountCell::checked_sum([withheld, CountCell::observed(12), withheld]);
    assert_eq!(total, Ok(CountCell::Suppressed { lo: 12, hi: 30 }));
    let mut sound = record();
    sound.remains_unit_count = total.expect("a sum");
    let encoded = sound.to_canonical_bytes().expect("a lawful total");
    assert_eq!(
        SyntheticDecedentRecord::decode_canonical(&encoded),
        Ok(sound)
    );
    sound.cohort_cell_count = sound.remains_unit_count;
    refuses(sound.to_canonical_bytes(), "cohort_cell_count");

    // A missing month leaves no number behind, whatever it is added to.
    let missing = CountCell::checked_sum([withheld, CountCell::MissingShutdown, withheld]);
    assert_eq!(missing, Ok(CountCell::MissingShutdown));
}
