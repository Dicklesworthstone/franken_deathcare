//! Native WONDER operator reads use the shared S0 parser.
//!
//! Existing public types and parse_export keep their paths. Only file I/O and
//! the read-only operator command remain in the ingest closure.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;

use fdcare_core::rights::firewall::push_json_str;
use fdcare_core::rights::source_manifest::SnapshotRefusal;

use fdcare_core::rights::native_wonder::{
    MAX_COUNTY_BYTES, MAX_EXPORT_BYTES, MAX_SIDECAR_BYTES, MAX_TERMS_BYTES,
};
pub use fdcare_core::rights::native_wonder::{
    Revision, SourceCount, SourceRate, WonderBasis, WonderBatch, WonderMetadata, WonderRow,
    parse_export,
};

fn invalid(detail: &'static str) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(Some("1.02".into()), detail)
}

fn quoted(text: &str) -> String {
    let mut out = String::new();
    push_json_str(&mut out, text);
    out
}

fn read_file(path: &str, max: usize) -> Result<Vec<u8>, SnapshotRefusal> {
    let file = std::fs::File::open(Path::new(path)).map_err(|_| {
        SnapshotRefusal::source_missing(Some("1.02".into()), "cannot open WONDER input")
    })?;
    let metadata = file
        .metadata()
        .map_err(|_| invalid("cannot inspect input"))?;
    if !metadata.is_file() || metadata.len() > max as u64 {
        return Err(invalid("input must be a bounded regular file"));
    }
    let mut bytes = Vec::new();
    file.take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid("input read failed"))?;
    if bytes.len() > max {
        return Err(invalid("input grew beyond budget"));
    }
    Ok(bytes)
}

/// Read-only operator command emitting a summary followed by normalized JSONL rows.
pub fn run_cli(args: &[String]) -> i32 {
    let mut options = BTreeMap::new();
    if args.len() != 8
        || args.as_chunks::<2>().0.iter().any(|pair| {
            !matches!(
                pair[0].as_str(),
                "--config" | "--data" | "--counties" | "--terms"
            ) || options.insert(pair[0].as_str(), pair[1].as_str()).is_some()
        })
    {
        eprintln!(
            "usage: fdcare-ingest wonder-read --config META.toml --data EXPORT.tsv --counties PINNED_FIPS.txt --terms TERMS.txt"
        );
        return 2;
    }
    let result = (|| {
        let metadata =
            WonderMetadata::from_toml(&read_file(options["--config"], MAX_SIDECAR_BYTES)?)?;
        let bytes = read_file(options["--data"], MAX_EXPORT_BYTES)?;
        let counties = read_file(options["--counties"], MAX_COUNTY_BYTES)?;
        let terms = read_file(options["--terms"], MAX_TERMS_BYTES)?;
        parse_export(&bytes, metadata, &counties, &terms)
    })();
    match result {
        Ok(batch) => {
            let out = std::io::stdout();
            let mut out = out.lock();
            let write = (|| -> std::io::Result<()> {
                writeln!(
                    out,
                    "{{\"ok\":true,\"command\":\"wonder-read\",\"lane\":{},\"edition\":{},\"data_vintage\":{},\"pop_vintage\":{},\"metadata_basis\":\"operator-declared\",\"terms_sha256\":\"{}\",\"county_catalog_sha256\":\"{}\",\"raw_sha256\":\"{}\",\"normalized_digest\":\"{}\",\"publisher_notes_digest\":\"{}\",\"row_count\":\"{}\",\"witnessed\":false}}",
                    quoted(batch.metadata.basis.lane()),
                    quoted(&batch.metadata.edition),
                    quoted(&batch.metadata.data_vintage.to_string()),
                    quoted(&batch.metadata.population_vintage),
                    batch.metadata.terms_sha256,
                    batch.metadata.county_catalog_sha256,
                    batch.raw_sha256,
                    batch.normalized_digest(),
                    batch.publisher_notes_digest,
                    batch.rows().len()
                )?;
                for row in batch.rows() {
                    writeln!(out, "{}", row.to_json_line())?;
                }
                out.flush()
            })();
            if write.is_err() { 5 } else { 0 }
        }
        Err(error) => {
            println!("{}", error.to_json_line());
            error.exit_code
        }
    }
}
