//! Native StatCan operator reads use the shared S0 parser and interpretation.
//!
//! Existing public paths and write_jsonl remain compatible. Only bounded file
//! reads and the operator command write to external I/O in the ingest closure.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::ops::{Deref, DerefMut};
use std::path::Path;

use fdcare_core::rights::native_statcan::StatCanBatch as SharedStatCanBatch;
use fdcare_core::rights::source_manifest::SnapshotRefusal;
use fdcare_core::time::CivilDate;

pub use fdcare_core::rights::native_statcan::{
    MAX_CSV_BYTES, MAX_METADATA_BYTES, PRODUCT_ID, STALE_AFTER_DAYS,
    StatCanChange, StatCanComparison, StatCanMetadata, StatCanObservation,
    StatCanRevision, StatCanValue, parse_date, vintage_freshness,
};
use crate::snapshot::read_bounded;

fn invalid(detail: &'static str) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(Some("1.22".into()), detail)
}

/// Compatibility wrapper retaining the ingest writer API around the shared parser.
#[derive(Clone, Debug)]
pub struct StatCanBatch(SharedStatCanBatch);

impl Deref for StatCanBatch {
    type Target = SharedStatCanBatch;
    fn deref(&self) -> &Self::Target { &self.0 }
}

impl DerefMut for StatCanBatch {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.0 }
}

impl StatCanBatch {
    pub fn parse(metadata: StatCanMetadata, csv: &[u8]) -> Result<Self, SnapshotRefusal> {
        SharedStatCanBatch::parse(metadata, csv).map(Self)
    }

    pub fn write_jsonl(
        &self,
        out: &mut impl Write,
        as_of: CivilDate,
        gate_eligible: bool,
    ) -> Result<i32, SnapshotRefusal> {
        let mut bytes = Vec::new();
        let exit = self.0.write_jsonl(&mut bytes, as_of, gate_eligible)?;
        out.write_all(&bytes).map_err(|_| invalid("cannot write StatCan batch output"))?;
        Ok(exit)
    }
}

/// Executable native reader. Paths are read-only, and no network access or
/// forecast resolution is performed by this command.
pub fn run_cli(args: &[String]) -> i32 {
    const USAGE: &str = "usage: fdcare-ingest statcan-read --metadata WDS.json --data 13100768.csv --as-of YYYY-MM-DD [--gate-eligible]";
    let mut options = BTreeMap::new();
    let mut gate_eligible = false;
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--gate-eligible" && !gate_eligible {
            gate_eligible = true;
            index += 1;
            continue;
        }
        if !matches!(args[index].as_str(), "--metadata" | "--data" | "--as-of")
            || index + 1 >= args.len()
            || options
                .insert(args[index].as_str(), args[index + 1].as_str())
                .is_some()
        {
            eprintln!("{USAGE}");
            return 2;
        }
        index += 2;
    }
    if options.len() != 3 {
        eprintln!("{USAGE}");
        return 2;
    }
    let result = (|| {
        let metadata = read_bounded(Path::new(options["--metadata"]), MAX_METADATA_BYTES)
            .map_err(|_| invalid("cannot read bounded StatCan metadata file"))?;
        let csv = read_bounded(Path::new(options["--data"]), MAX_CSV_BYTES)
            .map_err(|_| invalid("cannot read bounded StatCan CSV file"))?;
        let metadata = StatCanMetadata::parse(&metadata)?;
        let batch = StatCanBatch::parse(metadata, &csv)?;
        let as_of = parse_date(options["--as-of"])?;
        batch.write_jsonl(&mut io::stdout().lock(), as_of, gate_eligible)
    })();
    match result {
        Ok(exit) => exit,
        Err(refusal) => {
            eprintln!("{}", refusal.to_json_line());
            refusal.exit_code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (StatCanMetadata, Vec<u8>) {
        let metadata = StatCanMetadata::parse(br#"{"productId":"13100768","cubeStartDate":"2026-01-03","cubeEndDate":"2026-05-02","releaseTime":"2026-05-03T12:30:00Z","frequencyCode":2}"#).unwrap();
        let csv = b"REF_DATE,GEO,DGUID,Age group,Sex,UOM,UOM_ID,SCALAR_FACTOR,SCALAR_ID,VECTOR,COORDINATE,VALUE,STATUS,SYMBOL,TERMINATED,DECIMALS\n2026-05-02,Ontario,2021A000235,All ages,Both sexes,Number,223,units,0,v1,1.1.1,12,,p,,0\n".to_vec();
        (metadata, csv)
    }

    #[test]
    fn compatibility_writer_and_source_accessors_match_the_shared_parser() {
        let (metadata, csv) = fixture();
        let shared = SharedStatCanBatch::parse(metadata.clone(), &csv).unwrap();
        let wrapper = StatCanBatch::parse(metadata, &csv).unwrap();
        assert_eq!(wrapper.metadata, shared.metadata);
        assert_eq!(wrapper.observations(), shared.observations());
        assert_eq!(wrapper.canonical_digest(), shared.canonical_digest());
        let mut expected = Vec::new();
        let mut actual = Vec::new();
        let at = parse_date("2026-06-17").unwrap();
        assert_eq!(shared.write_jsonl(&mut expected, at, false).unwrap(), 4);
        assert_eq!(wrapper.write_jsonl(&mut actual, at, false).unwrap(), 4);
        assert_eq!(actual, expected);
    }

    #[test]
    fn writer_errors_stay_explicit_and_stale_gate_refusal_precedes_output() {
        struct RejectWriter { writes: usize }
        impl Write for RejectWriter {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                self.writes += 1;
                Err(io::Error::other("synthetic unavailable output"))
            }
            fn flush(&mut self) -> io::Result<()> { Ok(()) }
        }
        let (metadata, csv) = fixture();
        let wrapper = StatCanBatch::parse(metadata, &csv).unwrap();
        let mut writer = RejectWriter { writes: 0 };
        let stale = wrapper.write_jsonl(&mut writer, parse_date("2026-06-17").unwrap(), true).unwrap_err();
        assert_eq!(stale.code_num, 234);
        assert_eq!(writer.writes, 0);
        let failure = wrapper.write_jsonl(&mut writer, parse_date("2026-06-16").unwrap(), false).unwrap_err();
        assert_eq!(failure.code_num, 251);
        assert_eq!(writer.writes, 1);
    }
}
