//! Golden generator for `FMT-TRUSTBASE-1` (plan §29.3 `ADR-SUB-12`, App. H.24).
//!
//! Every valid vector is written by `trust_base::encode` from the synthetic inventories below, and
//! every malformed one is such a file with one defect. The file carries its own digest, so unless
//! the digest is the defect it is made right again: the reader has to find the defect itself.
//! The format has no older version; version 0 must be refused.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{canonical_digest, parse_toml};
use fdcare_ledger::formats::{N_MINUS_1_NONE_TOKEN, bytes_to_hex};

use super::toml_basic_string;
use crate::trust_base::{ClosureTrust, Profile, decode, encode};

pub(super) const FORMAT: &str = "FMT-TRUSTBASE-1";

/// Frozen schema signature; its BLAKE3 is `registries/formats.toml`'s `schema_digest`.
const SCHEMA_SIGNATURE: &str = "FMT-TRUSTBASE-1|v1|text-toml-strict|schema=fdcare.trust_base/1\
|meta=schema,owner,edit,milestone,digest|closure=ingest,main\
|row=id,status(active),toolchain,lock,packages,capsules,build_scripts,platform,clocks,entropy,threads,lifetimes,profile\
|capsule=crate,kind(native|unsafe),contract|digest_row=crate,digest|name=name version\
|profile=features,panic,opt_level,target,allocator|order=ascending,unique|spelling=canonical";

/// One golden vector.
struct Vector {
    name: &'static str,
    kind: &'static str,
    valid: bool,
    payload: String,
    note: &'static str,
}

fn digest(label: &str) -> Digest32 {
    Digest32::blake3(format!("fdcare:formats:trust-base:{label}").as_bytes())
}

/// A closure that trusts nothing beyond safe Rust.
fn bare(name: &str, packages: usize) -> ClosureTrust {
    ClosureTrust {
        closure: name.to_owned(),
        toolchain: "nightly-2026-08-31".to_owned(),
        lock: digest(&format!("{name}:lock")),
        packages,
        capsules: BTreeMap::new(),
        build_scripts: BTreeMap::new(),
        platform: BTreeMap::new(),
        clocks: BTreeSet::new(),
        entropy: BTreeSet::new(),
        threads: BTreeSet::new(),
        lifetimes: BTreeSet::new(),
        profile: Profile {
            features: digest(&format!("{name}:features")),
            panic: "unwind".to_owned(),
            opt_level: "0".to_owned(),
            target: "x86_64-unknown-linux-gnu".to_owned(),
            allocator: "system".to_owned(),
        },
    }
}

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

fn digests(label: &str, list: &[&str]) -> BTreeMap<String, Digest32> {
    list.iter()
        .map(|name| ((*name).to_owned(), digest(&format!("{label}:{name}"))))
        .collect()
}

fn capsules(list: &[(&str, &str)]) -> BTreeMap<String, (String, Digest32)> {
    list.iter()
        .map(|(name, kind)| {
            let contract = digest(&format!("capsule:{name}"));
            ((*name).to_owned(), ((*kind).to_owned(), contract))
        })
        .collect()
}

fn typical() -> Vec<ClosureTrust> {
    let ingest = ClosureTrust {
        capsules: capsules(&[("storage 0.5.1", "native"), ("syscalls 1.1.6", "unsafe")]),
        build_scripts: digests("script", &["storage 0.5.1"]),
        platform: digests("platform", &["syscalls 1.1.6"]),
        clocks: names(&["fetcher 0.1.0"]),
        entropy: names(&["seeds 0.4.3"]),
        threads: names(&["runtime 0.6.2"]),
        lifetimes: names(&["buffers 1.12.2", "syscalls 1.1.6"]),
        ..bare("ingest", 5)
    };
    let main = ClosureTrust {
        capsules: capsules(&[("syscalls 1.1.6", "unsafe")]),
        clocks: names(&["cli 0.1.0"]),
        threads: names(&["runtime 0.7.0"]),
        ..bare("main", 3)
    };
    vec![ingest, main]
}

fn boundary() -> Vec<ClosureTrust> {
    let twice = ["syscalls 0.12.1", "syscalls 1.1.6"];
    let ingest = ClosureTrust {
        // Two versions of one package, a build tag, and every character a name may hold.
        capsules: capsules(&[
            ("A_z-0.9+b 1.0.0-rc.1+wasi_x", "unsafe"),
            (twice[0], "native"),
            (twice[1], "unsafe"),
        ]),
        build_scripts: digests("script", &twice),
        platform: digests("platform", &twice),
        clocks: names(&twice),
        entropy: names(&twice),
        threads: names(&twice),
        lifetimes: names(&twice),
        ..bare("ingest", usize::MAX >> 1)
    };
    let mut main = bare("main", 0);
    main.profile.panic = "abort".to_owned();
    main.profile.opt_level = "z".to_owned();
    main.profile.allocator = "global".to_owned();
    vec![ingest, main]
}

fn swap(text: &str, from: &str, to: &str) -> Result<String, String> {
    if from == to || !text.contains(from) {
        return Err(format!(
            "{FORMAT} golden edit target {from:?} is absent or unchanged"
        ));
    }
    Ok(text.replacen(from, to, 1))
}

/// The digest line a file should carry, or nothing when the file is not TOML.
fn own_digest(text: &str) -> Option<String> {
    let doc = parse_toml(text).ok()?;
    Some(canonical_digest(&doc).to_hex())
}

/// One edit, then the digest made right for the edited file.
fn resealed(good: &str, from: &str, to: &str) -> Result<String, String> {
    let edited = swap(good, from, to)?;
    let old = own_digest(good).ok_or("a valid file has a digest")?;
    let new = own_digest(&edited).ok_or("the edited file is no longer TOML")?;
    swap(&edited, &old, &new)
}

/// The payload with the version this reader knows, for a payload whose version is all that is wrong.
pub(super) fn at_current_version(payload: &str) -> String {
    let current = payload.replacen("\"fdcare.trust_base/0\"", "\"fdcare.trust_base/1\"", 1);
    match (own_digest(payload), own_digest(&current)) {
        (Some(old), Some(new)) => current.replacen(&old, &new, 1),
        _ => current,
    }
}

fn vectors() -> Result<Vec<Vector>, String> {
    let good = |kind, payload, note| Vector {
        name: kind,
        kind,
        valid: true,
        payload,
        note,
    };
    let bad = |name, payload, note| Vector {
        name,
        kind: "malformed",
        valid: false,
        payload,
        note,
    };
    let text = encode(&typical());
    let edit = |from: &str, to: &str| resealed(&text, from, to);
    let kept = "  \"buffers 1.12.2\",\n  \"syscalls 1.1.6\",\n";
    let [ingest, main] = <[ClosureTrust; 2]>::try_from(typical()).map_err(|_| "two closures")?;
    Ok(vec![
        good(
            "minimal",
            encode(&[bare("ingest", 1), bare("main", 1)]),
            "two closures of one package each, with nothing to record",
        ),
        good(
            "typical",
            text.clone(),
            "a native and an unsafe capsule, a build script, a platform interface, a clock, entropy, threads, lifetimes",
        ),
        good(
            "boundary",
            encode(&boundary()),
            "two versions of one package in every list, the widest name alphabet, the largest and smallest package count",
        ),
        bad(
            "malformed_version_0",
            edit("trust_base/1", "trust_base/0")?,
            "there is no version 0 to read",
        ),
        bad(
            "malformed_unknown_version",
            edit("trust_base/1", "trust_base/2")?,
            "N+1 version refused",
        ),
        bad(
            "malformed_stale_digest",
            swap(&text, "packages = 5", "packages = 6")?,
            "a changed count under the old digest",
        ),
        bad(
            "malformed_unknown_key",
            edit("packages = 5\n", "packages = 5\nreviewed = true\n")?,
            "a key the format does not define",
        ),
        bad(
            "malformed_missing_key",
            edit("packages = 5\n", "")?,
            "the package count is absent",
        ),
        bad(
            "malformed_duplicate_key",
            swap(&text, "packages = 5\n", "packages = 5\npackages = 5\n")?,
            "a key twice",
        ),
        bad(
            "malformed_wrong_type",
            edit("packages = 5\n", "packages = \"5\"\n")?,
            "a count written as text",
        ),
        bad(
            "malformed_negative_count",
            edit("packages = 5\n", "packages = -5\n")?,
            "fewer than no packages",
        ),
        bad(
            "malformed_retired_closure",
            edit("status = \"active\"", "status = \"tombstoned\"")?,
            "a closure that is compiled is not retired",
        ),
        bad(
            "malformed_capsule_kind",
            edit("kind = \"native\"", "kind = \"safe\"")?,
            "a capsule is native or unsafe",
        ),
        bad(
            "malformed_duplicate_capsule",
            edit(
                "  { crate = \"syscalls 1.1.6\", kind",
                "  { crate = \"storage 0.5.1\", kind",
            )?,
            "the same package twice among the capsules",
        ),
        bad(
            "malformed_duplicate_name",
            edit(kept, "  \"buffers 1.12.2\",\n  \"buffers 1.12.2\",\n")?,
            "the same package twice in a list",
        ),
        bad(
            "malformed_unsorted_names",
            edit(kept, "  \"syscalls 1.1.6\",\n  \"buffers 1.12.2\",\n")?,
            "packages out of ascending order",
        ),
        bad(
            "malformed_name_without_version",
            edit("\"fetcher 0.1.0\"", "\"fetcher\"")?,
            "a package without its version",
        ),
        bad(
            "malformed_uppercase_digest",
            {
                let lock = digest("ingest:lock").to_hex();
                edit(&lock, &lock.to_ascii_uppercase())?
            },
            "a second spelling of the same digest",
        ),
        bad(
            "malformed_whitespace",
            swap(&text, "packages = 5\n", "packages  = 5\n")?,
            "a second spelling of the same line",
        ),
        bad(
            "malformed_comment",
            swap(&text, "[meta]\n", "# reviewed\n[meta]\n")?,
            "a comment the encoder did not write",
        ),
        bad(
            "malformed_omitted_closure",
            encode(std::slice::from_ref(&ingest)),
            "the main closure is absent",
        ),
        bad(
            "malformed_swapped_closures",
            encode(&[main.clone(), ingest]),
            "closures out of order",
        ),
        bad(
            "malformed_repeated_closure",
            encode(&[main.clone(), main]),
            "the main closure stands in for ingest",
        ),
    ])
}

/// `Ok(false)`: a valid payload never uses an older version, because there is none.
pub(super) fn validate(payload: &str) -> Result<bool, String> {
    decode(payload)
        .map(|_| false)
        .map_err(|e| format!("{FORMAT} refused {}: {}", e.code, e.detail))
}

/// The golden fixture text.
pub(super) fn golden_toml() -> Result<String, String> {
    let vectors = vectors()?;
    let hex = |text: &str| Digest32::blake3(text.as_bytes()).to_hex();
    let typical = vectors
        .iter()
        .find(|v| v.kind == "typical")
        .ok_or("no typical vector")?;
    let mut out = format!(
        "# Frozen text-toml-strict format golden fixture (`golden:formats-m0`, ADR-LEDGER-03, ADR-SUB-12).\n\
         # Generated by `cargo run -p xtask -- freeze-formats --emit-golden {FORMAT}` from the real\n\
         # xtask::trust_base encoder; each malformed vector is its output with one defect.\n\n\
         [format]\nid = \"{FORMAT}\"\nowner_section = \"§29.3\"\nowning_bead = \"BD-064\"\n\
         version = 1\nn_minus_1_version = \"{N_MINUS_1_NONE_TOKEN}\"\nkind = \"text_toml\"\n\
         decoder_crate = \"xtask\"\ndecoder_module = \"xtask::trust_base\"\n\
         schema_signature = {}\nschema_digest = \"{}\"\nsource_digest = \"{}\"\nvector_count = {}\n",
        toml_basic_string(SCHEMA_SIGNATURE),
        hex(SCHEMA_SIGNATURE),
        hex(&typical.payload),
        vectors.len()
    );
    for v in &vectors {
        let _ = write!(
            out,
            "\n[[vector]]\nname = \"{}\"\nkind = \"{}\"\nexpect_ok = {}\nbyte_len = {}\nblake3 = \"{}\"\nhex = \"{}\"\nnote = {}\n",
            v.name,
            v.kind,
            v.valid,
            v.payload.len(),
            hex(&v.payload),
            bytes_to_hex(v.payload.as_bytes()),
            toml_basic_string(v.note)
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_vector_reads_or_is_refused_for_its_own_reason() {
        let mut seen = BTreeSet::new();
        for v in vectors().expect("vectors") {
            assert!(seen.insert(v.name), "{} twice", v.name);
            let read = validate(&v.payload);
            assert_eq!(read.is_ok(), v.valid, "{}: {read:?}", v.name);
            let Err(why) = read else { continue };
            // What the reader must name. A file that only fails to match its canonical spelling is
            // one whose defect is the spelling, the order or the digest.
            let expected = match v.name {
                "malformed_version_0" => "fdcare.trust_base/0",
                "malformed_unknown_version" => "fdcare.trust_base/2",
                "malformed_missing_key" | "malformed_wrong_type" => "'packages'",
                "malformed_duplicate_key" => "duplicate",
                "malformed_negative_count" => "number too small",
                "malformed_capsule_kind" => "\"safe\"",
                "malformed_name_without_version" => "\"fetcher\"",
                "malformed_omitted_closure"
                | "malformed_swapped_closures"
                | "malformed_repeated_closure" => "expected [\"ingest\", \"main\"]",
                _ => "canonical form",
            };
            assert!(why.contains(expected), "{}: {why}", v.name);
        }
    }

    #[test]
    fn version_0_differs_from_a_valid_file_only_in_its_version() {
        let old = vectors()
            .expect("vectors")
            .into_iter()
            .find(|v| v.name == "malformed_version_0")
            .expect("version 0");
        let current = at_current_version(&old.payload);
        assert_eq!(current, encode(&typical()));
        assert_eq!(validate(&current), Ok(false));
    }
}
