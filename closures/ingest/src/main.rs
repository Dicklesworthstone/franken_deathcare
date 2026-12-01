//! Operator aggregate snapshot capture in the isolated ingest closure.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::Path;

use fdcare_core::rights::vintage::{MAX_CONTENT_BYTES, MAX_TERMS_BYTES};
use fdcare_ingest::snapshot::{capture, read_bounded, read_config};

fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    if arguments.as_slice() == ["--help"] || arguments.as_slice() == ["help"] {
        println!(
            "fdcare-ingest snapshot --root ABSOLUTE_DIRECTORY --config CONFIG.toml --data AGGREGATES.csv --terms TERMS.txt"
        );
        return;
    }
    let mut options = BTreeMap::new();
    if arguments.first().map(String::as_str) != Some("snapshot") || arguments.len() != 9 {
        usage();
    }
    for pair in arguments[1..].as_chunks::<2>().0 {
        if !matches!(
            pair[0].as_str(),
            "--root" | "--config" | "--data" | "--terms"
        ) || options.insert(pair[0].as_str(), pair[1].as_str()).is_some()
        {
            usage();
        }
    }
    let result = (|| {
        let config = read_config(Path::new(options["--config"]))?;
        let content = read_bounded(Path::new(options["--data"]), MAX_CONTENT_BYTES)?;
        let terms = read_bounded(Path::new(options["--terms"]), MAX_TERMS_BYTES)?;
        capture(Path::new(options["--root"]), &config, &content, &terms)
    })();
    match result {
        Ok(receipt) => println!(
            "{{\"manifest_digest\":\"{}\",\"first_manifest_digest\":\"{}\",\"is_first_capture\":{},\"observation_count\":{},\"fetched_micros\":{}}}",
            receipt.manifest_digest.to_hex(),
            receipt.first_manifest_digest.to_hex(),
            receipt.is_first_capture,
            receipt.observation_count,
            receipt.fetched.as_micros()
        ),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(i32::from(error.exit_code()));
        }
    }
}

fn usage() -> ! {
    eprintln!(
        "usage: fdcare-ingest snapshot --root ABSOLUTE_DIRECTORY --config CONFIG.toml --data AGGREGATES.csv --terms TERMS.txt"
    );
    std::process::exit(2)
}
