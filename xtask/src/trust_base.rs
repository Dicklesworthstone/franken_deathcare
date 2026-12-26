//! What each admitted closure trusts beyond safe Rust (plan §29.3 `ADR-SUB-12`, App. H.24,
//! `FMT-TRUSTBASE-1`).
//!
//! `check-trust-base` walks the real dependency graph of the main and ingest closures and finds
//! every package that contains `unsafe` or native code, runs a build script, calls the platform,
//! reads a clock or entropy, starts threads, or hands objects across a lifetime boundary. It then
//! compares that with `registries/trust_base.toml`: a boundary nobody recorded refuses 512, and any
//! other difference refuses 513. `check-profile` compares Cargo's own build plan for the lab and
//! the shipped binaries (512). Its planted run also covers `KILL-SUB-1`: a second runtime in main.
//!
//! What a pass means: the recorded boundaries are the ones in the source that would be compiled.
//! It does not mean that they are sound, and never that a process is free of `unsafe`.

#![forbid(unsafe_code)]

mod observe;
mod second_runtime;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{TomlDocument, TomlValue, canonical_digest, parse_toml};

use crate::e2e::{Expect, JsonValue, Script, Step};

pub const TRUST_BASE_REGISTRY: &str = "registries/trust_base.toml";
const SCHEMA: &str = "fdcare.trust_base/1";
/// A registry larger than this is refused before it is parsed.
const MAX_BYTES: usize = 1 << 20;
/// The closures admitted at M0, in the order the registry lists them.
pub const CLOSURES: [&str; 2] = ["ingest", "main"];
const HEADER: &str = "\
# What each admitted closure trusts beyond safe Rust (App. H.24, ADR-SUB-12; FMT-TRUSTBASE-1).
# Written by `xtask check-trust-base --write` from the sources that would be compiled; read the
# difference before committing it. `contract` binds a package's checksum to what was found in it.
";

/// A refusal of either command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustFailure {
    pub code: u16,
    pub exit: i32,
    pub detail: String,
}

impl TrustFailure {
    fn malformed(detail: impl Into<String>) -> Self {
        Self {
            code: 526,
            exit: 8,
            detail: detail.into(),
        }
    }
    fn unlisted(detail: impl Into<String>) -> Self {
        Self {
            code: 512,
            exit: 8,
            detail: detail.into(),
        }
    }
    fn drift(detail: impl Into<String>) -> Self {
        Self {
            code: 513,
            exit: 6,
            detail: detail.into(),
        }
    }
}

/// How a binary is built, as far as its behaviour can depend on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    /// Digest over every compiled package and the features it is compiled with.
    pub features: Digest32,
    pub panic: String,
    pub opt_level: String,
    pub target: String,
    pub allocator: String,
}

/// One closure's inventory. Packages are named `name version`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosureTrust {
    pub closure: String,
    pub toolchain: String,
    /// Digest of the closure's `Cargo.lock`.
    pub lock: Digest32,
    pub packages: usize,
    /// Package to kind (`native` or `unsafe`) and boundary contract digest.
    pub capsules: BTreeMap<String, (String, Digest32)>,
    pub build_scripts: BTreeMap<String, Digest32>,
    pub platform: BTreeMap<String, Digest32>,
    pub clocks: BTreeSet<String>,
    pub entropy: BTreeSet<String>,
    pub threads: BTreeSet<String>,
    pub lifetimes: BTreeSet<String>,
    pub profile: Profile,
}

/// The names a list may hold: `name version`, both in Cargo's own alphabet.
fn is_package(name: &str) -> bool {
    let plain = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-'))
    };
    name.split_once(' ')
        .is_some_and(|(name, version)| plain(name) && plain(version))
}

/// The registry's one spelling of an inventory.
#[must_use]
pub fn encode(closures: &[ClosureTrust]) -> String {
    let mut body = String::new();
    for c in closures {
        let digests = |rows: &BTreeMap<String, Digest32>| {
            rows.iter()
                .map(|(p, d)| format!("  {{ crate = \"{p}\", digest = \"{}\" }},\n", d.to_hex()))
                .collect::<String>()
        };
        let names = |rows: &BTreeSet<String>| {
            rows.iter()
                .map(|p| format!("  \"{p}\",\n"))
                .collect::<String>()
        };
        let capsules: String = c
            .capsules
            .iter()
            .map(|(p, (kind, d))| {
                format!(
                    "  {{ crate = \"{p}\", kind = \"{kind}\", contract = \"{}\" }},\n",
                    d.to_hex()
                )
            })
            .collect();
        let p = &c.profile;
        let _ = write!(
            body,
            "\n[[closure]]\nid = \"{}\"\nstatus = \"active\"\ntoolchain = \"{}\"\nlock = \"{}\"\npackages = {}\n\
             capsules = [\n{capsules}]\nbuild_scripts = [\n{}]\nplatform = [\n{}]\n\
             clocks = [\n{}]\nentropy = [\n{}]\nthreads = [\n{}]\nlifetimes = [\n{}]\n\
             profile = {{ features = \"{}\", panic = \"{}\", opt_level = \"{}\", target = \"{}\", allocator = \"{}\" }}\n",
            c.closure,
            c.toolchain,
            c.lock.to_hex(),
            c.packages,
            digests(&c.build_scripts),
            digests(&c.platform),
            names(&c.clocks),
            names(&c.entropy),
            names(&c.threads),
            names(&c.lifetimes),
            p.features.to_hex(),
            p.panic,
            p.opt_level,
            p.target,
            p.allocator,
        );
    }
    let text = |digest: &str| {
        format!(
            "{HEADER}\n[meta]\nschema = \"{SCHEMA}\"\nowner = \"§29.3\"\nedit = \"generated\"\nmilestone = \"M0\"\ndigest = \"{digest}\"\n{body}"
        )
    };
    // The digest leaves itself out, so any placeholder gives the final one.
    let digest = parse_toml(&text(&"0".repeat(64)))
        .map(|doc| canonical_digest(&doc).to_hex())
        .unwrap_or_default();
    text(&digest)
}

type Table = BTreeMap<String, TomlValue>;

fn text_of(t: &Table, key: &str) -> Result<String, String> {
    t.get(key)
        .and_then(TomlValue::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("missing or non-text '{key}'"))
}
fn digest_of(t: &Table, key: &str) -> Result<Digest32, String> {
    Digest32::from_hex(&text_of(t, key)?).map_err(|e| format!("'{key}' is not a digest: {e}"))
}
fn list_of<'a>(t: &'a Table, key: &str) -> Result<&'a [TomlValue], String> {
    t.get(key)
        .and_then(TomlValue::as_array)
        .ok_or_else(|| format!("missing or non-list '{key}'"))
}
fn package_of(name: String) -> Result<String, String> {
    if is_package(&name) {
        Ok(name)
    } else {
        Err(format!("{name:?} is not a package name and version"))
    }
}
fn names_of(t: &Table, key: &str) -> Result<BTreeSet<String>, String> {
    list_of(t, key)?
        .iter()
        .map(|v| package_of(v.as_str().ok_or(format!("non-text in '{key}'"))?.to_owned()))
        .collect()
}
fn rows_of<T>(
    t: &Table,
    key: &str,
    read: impl Fn(&Table) -> Result<T, String>,
) -> Result<BTreeMap<String, T>, String> {
    list_of(t, key)?
        .iter()
        .map(|v| {
            let row = v.as_table().ok_or(format!("non-table in '{key}'"))?;
            Ok((package_of(text_of(row, "crate")?)?, read(row)?))
        })
        .collect()
}

fn closure_of(t: &Table) -> Result<ClosureTrust, String> {
    let profile = t
        .get("profile")
        .and_then(TomlValue::as_table)
        .ok_or("missing 'profile'")?;
    Ok(ClosureTrust {
        closure: text_of(t, "id")?,
        toolchain: text_of(t, "toolchain")?,
        lock: digest_of(t, "lock")?,
        packages: match t.get("packages") {
            Some(TomlValue::Int(n)) => usize::try_from(*n).map_err(|e| e.to_string())?,
            _ => return Err("missing or non-integer 'packages'".to_owned()),
        },
        capsules: rows_of(t, "capsules", |row| {
            let kind = text_of(row, "kind")?;
            if !matches!(kind.as_str(), "native" | "unsafe") {
                return Err(format!("capsule kind {kind:?} is not 'native' or 'unsafe'"));
            }
            Ok((kind, digest_of(row, "contract")?))
        })?,
        build_scripts: rows_of(t, "build_scripts", |row| digest_of(row, "digest"))?,
        platform: rows_of(t, "platform", |row| digest_of(row, "digest"))?,
        clocks: names_of(t, "clocks")?,
        entropy: names_of(t, "entropy")?,
        threads: names_of(t, "threads")?,
        lifetimes: names_of(t, "lifetimes")?,
        profile: Profile {
            features: digest_of(profile, "features")?,
            panic: text_of(profile, "panic")?,
            opt_level: text_of(profile, "opt_level")?,
            target: text_of(profile, "target")?,
            allocator: text_of(profile, "allocator")?,
        },
    })
}

/// Reads a registry. There is one way to write each inventory, so unknown keys, duplicate or
/// unsorted rows, another layout and a stale digest are all refused by writing it out again.
///
/// # Errors
/// 526 with the first thing found wrong.
pub fn decode(text: &str) -> Result<Vec<ClosureTrust>, TrustFailure> {
    let bad = |detail: String| TrustFailure::malformed(format!("{TRUST_BASE_REGISTRY}: {detail}"));
    if text.len() > MAX_BYTES {
        return Err(bad(format!("{} bytes, over {MAX_BYTES}", text.len())));
    }
    let doc: TomlDocument = parse_toml(text).map_err(|e| bad(e.to_string()))?;
    let schema = doc
        .get("meta")
        .and_then(TomlValue::as_table)
        .and_then(|meta| meta.get("schema"))
        .and_then(TomlValue::as_str);
    if schema != Some(SCHEMA) {
        return Err(bad(format!(
            "schema {:?}, and this reader knows only {SCHEMA:?}",
            schema.unwrap_or("absent")
        )));
    }
    let closures = doc
        .get("closure")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| bad("no [[closure]] rows".to_owned()))?
        .iter()
        .map(|v| closure_of(v.as_table().ok_or("[[closure]] is not a table")?))
        .collect::<Result<Vec<_>, String>>()
        .map_err(bad)?;
    let listed: Vec<&str> = closures.iter().map(|c| c.closure.as_str()).collect();
    if listed != CLOSURES {
        return Err(bad(format!("closures {listed:?}, expected {CLOSURES:?}")));
    }
    let canonical = encode(&closures);
    if canonical != text {
        let line = canonical
            .lines()
            .zip(text.lines())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| canonical.lines().count().min(text.lines().count()))
            + 1;
        return Err(bad(format!(
            "line {line} is not in canonical form (unknown key, duplicate, order, layout or stale digest)"
        )));
    }
    Ok(closures)
}

/// Every difference between what is recorded and what the sources contain.
fn compare(recorded: &ClosureTrust, seen: &ClosureTrust) -> Vec<TrustFailure> {
    let name = &seen.closure;
    let mut out = Vec::new();
    let mut plain = |what: &str, old: &str, new: &str| {
        if old != new {
            out.push(TrustFailure::drift(format!(
                "{name}: {what} recorded as {old}, found {new}"
            )));
        }
    };
    plain("toolchain", &recorded.toolchain, &seen.toolchain);
    plain("Cargo.lock", &recorded.lock.to_hex(), &seen.lock.to_hex());
    plain(
        "packages",
        &recorded.packages.to_string(),
        &seen.packages.to_string(),
    );
    let capsules = |c: &ClosureTrust| {
        c.capsules
            .iter()
            .map(|(p, (kind, d))| (p.clone(), format!("{kind} {}", d.to_hex())))
            .collect::<BTreeMap<_, _>>()
    };
    let digests = |rows: &BTreeMap<String, Digest32>| {
        rows.iter()
            .map(|(p, d)| (p.clone(), d.to_hex()))
            .collect::<BTreeMap<_, _>>()
    };
    let names = |rows: &BTreeSet<String>| {
        rows.iter()
            .map(|p| (p.clone(), String::new()))
            .collect::<BTreeMap<_, _>>()
    };
    for (what, old, new) in [
        ("capsule", capsules(recorded), capsules(seen)),
        (
            "build script",
            digests(&recorded.build_scripts),
            digests(&seen.build_scripts),
        ),
        (
            "platform interface",
            digests(&recorded.platform),
            digests(&seen.platform),
        ),
        ("clock source", names(&recorded.clocks), names(&seen.clocks)),
        (
            "entropy source",
            names(&recorded.entropy),
            names(&seen.entropy),
        ),
        (
            "thread boundary",
            names(&recorded.threads),
            names(&seen.threads),
        ),
        (
            "lifetime boundary",
            names(&recorded.lifetimes),
            names(&seen.lifetimes),
        ),
    ] {
        for (p, d) in &new {
            match old.get(p) {
                None => out.push(TrustFailure::unlisted(format!(
                    "{name}: unlisted {what} {p}"
                ))),
                Some(before) if before != d => out.push(TrustFailure::drift(format!(
                    "{name}: {what} {p} has changed"
                ))),
                Some(_) => {}
            }
        }
        for p in old.keys().filter(|p| !new.contains_key(*p)) {
            out.push(TrustFailure::drift(format!(
                "{name}: {what} {p} is recorded but absent"
            )));
        }
    }
    out
}

/// Where two builds differ, in words. Empty when they are the same build.
fn profile_differences(a: &Profile, b: &Profile) -> Vec<String> {
    [
        ("features", a.features.to_hex(), b.features.to_hex()),
        ("panic", a.panic.clone(), b.panic.clone()),
        ("opt_level", a.opt_level.clone(), b.opt_level.clone()),
        ("target", a.target.clone(), b.target.clone()),
        ("allocator", a.allocator.clone(), b.allocator.clone()),
    ]
    .into_iter()
    .filter(|(_, a, b)| a != b)
    .map(|(what, a, b)| format!("{what} {a} against {b}"))
    .collect()
}

/// A closure's lab and shipped builds, and the packages whose features differ between them.
pub struct Builds {
    pub closure: String,
    pub lab: Profile,
    pub shipped: Profile,
    pub shared_packages: usize,
    pub differing: Vec<String>,
}

fn check_builds(b: &Builds, recorded: &ClosureTrust) -> Vec<TrustFailure> {
    let mut out: Vec<TrustFailure> = b
        .differing
        .iter()
        .map(|p| {
            TrustFailure::unlisted(format!(
                "{}: lab and shipped builds differ in {p}",
                b.closure
            ))
        })
        .collect();
    // The lab links other binaries, so its whole feature set is its own; shared packages are
    // compared one by one above.
    let lab = Profile {
        features: b.shipped.features,
        ..b.lab.clone()
    };
    for (what, other) in [
        ("lab and shipped builds", &lab),
        ("the registry and the shipped build", &recorded.profile),
    ] {
        out.extend(
            profile_differences(other, &b.shipped)
                .into_iter()
                .map(|d| TrustFailure::unlisted(format!("{}: {what} differ: {d}", b.closure))),
        );
    }
    out
}

/// The registry as recorded, with the digest of the bytes it was decoded from.
fn read_registry_and_digest(
    repo_root: &Path,
) -> Result<(Vec<ClosureTrust>, Digest32), TrustFailure> {
    let text = std::fs::read_to_string(repo_root.join(TRUST_BASE_REGISTRY))
        .map_err(|e| TrustFailure::malformed(format!("{TRUST_BASE_REGISTRY}: {e}")))?;
    Ok((decode(&text)?, Digest32::blake3(text.as_bytes())))
}

/// What a check read, as one digest: the bytes of the registry it compared against, and a canonical text of what it
/// observed in the sources that would be compiled. Both commands print it as `inputs_digest` when they pass, and
/// `e2e:trust-base-profile` records it with the build that printed it.
fn inputs_digest(registry: &Digest32, observed: &str) -> String {
    Digest32::blake3(
        format!(
            "fdcare:trust-base-inputs:v1:{}:{}",
            registry.to_hex(),
            Digest32::blake3(observed.as_bytes()).to_hex()
        )
        .as_bytes(),
    )
    .to_hex()
}

/// A canonical text of the observed builds, for [`inputs_digest`]: every dimension `check-profile` compares.
fn builds_text(builds: &[Builds]) -> String {
    let profile = |p: &Profile| {
        format!(
            "{} {} {} {} {}",
            p.features.to_hex(),
            p.panic,
            p.opt_level,
            p.target,
            p.allocator
        )
    };
    builds
        .iter()
        .map(|b| {
            format!(
                "{} {} lab {} shipped {} differing {}\n",
                b.closure,
                b.shared_packages,
                profile(&b.lab),
                profile(&b.shipped),
                b.differing.join(",")
            )
        })
        .collect()
}

fn quoted(s: &str) -> String {
    JsonValue::str(s).to_canonical_json()
}

fn verdict(command: &str, facts: &str, failures: &[TrustFailure]) -> (i32, String, String) {
    let Some(worst) = failures.first() else {
        return (
            0,
            format!("{{\"ok\":true,\"command\":\"{command}\"{facts}}}\n"),
            String::new(),
        );
    };
    // An unlisted boundary outranks drift, whichever was found first.
    let worst = failures.iter().find(|f| f.code == 512).unwrap_or(worst);
    let details: Vec<String> = failures
        .iter()
        .take(40)
        .map(|f| quoted(&f.detail))
        .collect();
    let stdout = format!(
        "{{\"ok\":false,\"command\":\"{command}\",\"refusal_code\":\"FDCARE-REF-{}\",\"exit_code\":{},\"failures\":{},\"first\":[{}]}}\n",
        worst.code,
        worst.exit,
        failures.len(),
        details.join(",")
    );
    let stderr = failures
        .iter()
        .take(40)
        .map(|f| format!("FDCARE-REF-{} {}\n", f.code, f.detail))
        .collect();
    (worst.exit, stdout, stderr)
}

fn unobserved(command: &str, detail: String) -> (i32, String, String) {
    // Nothing was learned about the closure, so nothing may pass.
    verdict(command, "", &[TrustFailure::drift(detail)])
}

fn counts(seen: &[ClosureTrust]) -> String {
    let each: Vec<String> = seen
        .iter()
        .map(|c| {
            format!(
                "{}:{{\"packages\":{},\"capsules\":{},\"native\":{},\"build_scripts\":{},\"platform\":{},\"clocks\":{},\"entropy\":{},\"threads\":{},\"lifetimes\":{}}}",
                quoted(&c.closure),
                c.packages,
                c.capsules.len(),
                c.capsules.values().filter(|(k, _)| k == "native").count(),
                c.build_scripts.len(),
                c.platform.len(),
                c.clocks.len(),
                c.entropy.len(),
                c.threads.len(),
                c.lifetimes.len()
            )
        })
        .collect();
    format!(",\"closures\":{{{}}}", each.join(","))
}

/// One defect in each part of a recorded inventory, by name. Each has to be refused.
fn one_defect_each(recorded: &[ClosureTrust]) -> Vec<(&'static str, Vec<ClosureTrust>)> {
    fn dropped<T>(rows: &mut BTreeMap<String, T>) {
        rows.pop_first();
    }
    fn dropped_name(rows: &mut BTreeSet<String>) {
        rows.pop_first();
    }
    let with = |change: &dyn Fn(&mut ClosureTrust)| {
        let mut all = recorded.to_vec();
        if let Some(main) = all.iter_mut().find(|c| c.closure == "main") {
            change(main);
        }
        all
    };
    let zero = Digest32::blake3(b"planted");
    vec![
        ("unlisted-capsule", with(&|c| dropped(&mut c.capsules))),
        (
            "changed-contract",
            with(&|c| {
                if let Some(row) = c.capsules.values_mut().next() {
                    row.1 = zero;
                }
            }),
        ),
        (
            "unlisted-build-script",
            with(&|c| dropped(&mut c.build_scripts)),
        ),
        ("unlisted-platform", with(&|c| dropped(&mut c.platform))),
        ("unlisted-clock", with(&|c| dropped_name(&mut c.clocks))),
        ("unlisted-entropy", with(&|c| dropped_name(&mut c.entropy))),
        ("unlisted-thread", with(&|c| dropped_name(&mut c.threads))),
        (
            "unlisted-lifetime",
            with(&|c| dropped_name(&mut c.lifetimes)),
        ),
        (
            "recorded-but-absent",
            with(&|c| {
                c.clocks.insert("absent 1.0.0".to_owned());
            }),
        ),
        ("stale-lock", with(&|c| c.lock = zero)),
        ("swapped-closures", {
            let mut all = recorded.to_vec();
            if let [a, b] = all.as_mut_slice() {
                std::mem::swap(&mut a.closure, &mut b.closure);
                all.reverse();
            }
            all
        }),
    ]
}

fn against(recorded: &[ClosureTrust], seen: &[ClosureTrust]) -> Vec<TrustFailure> {
    recorded
        .iter()
        .zip(seen)
        .flat_map(|(r, s)| compare(r, s))
        .collect()
}

fn check_trust_base(args: &[String], repo_root: &Path) -> (i32, String, String) {
    const NAME: &str = "check-trust-base";
    let mode = match args {
        [] => "check",
        [flag] if flag == "--write" => "write",
        [flag] if flag == "--print" => "print",
        [flag] if flag == "--planted" => "planted",
        _ => {
            return (
                2,
                String::new(),
                "Usage: xtask check-trust-base [--write|--print|--planted]\n".to_owned(),
            );
        }
    };
    let seen = match CLOSURES
        .iter()
        .map(|c| observe::closure(repo_root, c))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(seen) => seen,
        Err(e) => return unobserved(NAME, e),
    };
    if mode == "print" {
        return (0, encode(&seen), String::new());
    }
    if mode == "write" {
        return match std::fs::write(repo_root.join(TRUST_BASE_REGISTRY), encode(&seen)) {
            Ok(()) => verdict(NAME, &format!(",\"written\":true{}", counts(&seen)), &[]),
            Err(e) => (5, String::new(), format!("{TRUST_BASE_REGISTRY}: {e}\n")),
        };
    }
    let (recorded, registry) = match read_registry_and_digest(repo_root) {
        Ok(read) => read,
        Err(e) => return verdict(NAME, "", &[e]),
    };
    let inputs = inputs_digest(&registry, &encode(&seen));
    let failures = against(&recorded, &seen);
    if mode == "check" || !failures.is_empty() {
        return verdict(
            NAME,
            &format!("{},\"inputs_digest\":\"{inputs}\"", counts(&seen)),
            &failures,
        );
    }
    let cases: Vec<(&str, u16)> = one_defect_each(&recorded)
        .iter()
        .map(|(name, bad)| {
            let found = against(bad, &seen);
            let code = found.iter().map(|f| f.code).min().unwrap_or(0);
            (*name, code)
        })
        .collect();
    let missed = cases.iter().filter(|(_, code)| *code == 0).count();
    let list: Vec<String> = cases
        .iter()
        .map(|(name, code)| format!("\"{name}\":{code}"))
        .collect();
    let stdout = format!(
        "{{\"ok\":{},\"command\":\"{NAME}\",\"planted\":{},\"missed\":{missed},\"codes\":{{{}}},\"inputs_digest\":\"{inputs}\"}}\n",
        missed == 0,
        cases.len(),
        list.join(",")
    );
    (i32::from(missed != 0) * 8, stdout, String::new())
}

fn check_profile(args: &[String], repo_root: &Path) -> (i32, String, String) {
    const NAME: &str = "check-profile";
    let planted = match args {
        [] => false,
        [flag] if flag == "--planted" => true,
        _ => {
            return (
                2,
                String::new(),
                "Usage: xtask check-profile [--planted]\n".to_owned(),
            );
        }
    };
    let (recorded, registry) = match read_registry_and_digest(repo_root) {
        Ok(read) => read,
        Err(e) => return verdict(NAME, "", &[e]),
    };
    let builds = match CLOSURES
        .iter()
        .map(|c| observe::builds(repo_root, c))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(builds) => builds,
        Err(e) => return unobserved(NAME, e),
    };
    let inputs = inputs_digest(&registry, &builds_text(&builds));
    let failures: Vec<TrustFailure> = builds
        .iter()
        .zip(&recorded)
        .flat_map(|(b, r)| check_builds(b, r))
        .collect();
    if !planted || !failures.is_empty() {
        let facts: Vec<String> = builds
            .iter()
            .map(|b| {
                format!(
                    "{}:{{\"shared_packages\":{},\"panic\":{},\"opt_level\":{},\"target\":{},\"allocator\":{}}}",
                    quoted(&b.closure),
                    b.shared_packages,
                    quoted(&b.shipped.panic),
                    quoted(&b.shipped.opt_level),
                    quoted(&b.shipped.target),
                    quoted(&b.shipped.allocator)
                )
            })
            .collect();
        return verdict(
            NAME,
            &format!(
                ",\"closures\":{{{}}},\"inputs_digest\":\"{inputs}\"",
                facts.join(",")
            ),
            &failures,
        );
    }
    let mut missed = one_dimension_at_a_time(&builds, &recorded);
    let runtime = match second_runtime::shown(repo_root) {
        Ok((unrefused, facts)) => {
            missed.extend(unrefused);
            facts
        }
        Err(e) => return unobserved(NAME, e),
    };
    let stdout = format!(
        "{{\"ok\":{},\"command\":\"{NAME}\",\"planted\":{},\"missed\":{},\"second_runtime\":{runtime},\"inputs_digest\":\"{inputs}\"}}\n",
        missed.is_empty(),
        builds.len() * DIMENSIONS.len(),
        missed.len()
    );
    (i32::from(!missed.is_empty()) * 8, stdout, missed.concat())
}

type Change = fn(&mut Builds);
/// Each way in which a lab build could stop being the shipped build.
const DIMENSIONS: [(&str, Change); 5] = [
    ("features", |b| b.differing.push("planted 1.0.0".to_owned())),
    ("panic", |b| b.lab.panic.push('x')),
    ("opt_level", |b| b.lab.opt_level.push('x')),
    ("target", |b| b.lab.target.push('x')),
    ("allocator", |b| b.lab.allocator.push('x')),
];

/// Changes one dimension of one closure's lab build at a time, and names each change that is not
/// refused 512.
fn one_dimension_at_a_time(builds: &[Builds], recorded: &[ClosureTrust]) -> Vec<String> {
    let mut missed = Vec::new();
    for (b, r) in builds.iter().zip(recorded) {
        for (what, change) in DIMENSIONS {
            let mut other = Builds {
                closure: b.closure.clone(),
                lab: b.lab.clone(),
                shipped: b.shipped.clone(),
                shared_packages: b.shared_packages,
                differing: b.differing.clone(),
            };
            change(&mut other);
            let found = check_builds(&other, r);
            if found.is_empty() || found.iter().any(|f| f.code != 512) {
                missed.push(format!("{}: a changed {what} was not refused\n", b.closure));
            }
        }
    }
    missed
}

/// `xtask check-trust-base` and `xtask check-profile`.
#[must_use]
pub fn execute_subcommand(
    command: &str,
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    if command == "check-profile" {
        check_profile(args, repo_root)
    } else {
        check_trust_base(args, repo_root)
    }
}

/// `e2e:trust-base-profile`: both commands on the real closures, and a defect in every part.
#[must_use]
pub fn script() -> Script {
    let step = |name: &str, argv: &[&str], paths: &[(&str, JsonValue)]| {
        let expect = paths
            .iter()
            .try_fold(Expect::ok(), |e, (path, value)| {
                e.with_json_path(path, value.clone())
            })
            .expect("trust-base expectation");
        let argv = std::iter::once("xtask")
            .chain(argv.iter().copied())
            .map(ToOwned::to_owned)
            .collect();
        // Each check's record says which build ran it and on which inputs.
        Step::new(name, argv, expect).with_provenance()
    };
    let yes = || JsonValue::Bool(true);
    let codes: Vec<(String, JsonValue)> = [
        ("unlisted-capsule", 512),
        ("changed-contract", 513),
        ("unlisted-build-script", 512),
        ("unlisted-platform", 512),
        ("unlisted-clock", 512),
        ("unlisted-entropy", 512),
        ("unlisted-thread", 512),
        ("unlisted-lifetime", 512),
        ("recorded-but-absent", 513),
        ("stale-lock", 513),
        ("swapped-closures", 512),
    ]
    .iter()
    .map(|(name, code)| (format!("/codes/{name}"), JsonValue::Int(*code)))
    .collect();
    let mut planted: Vec<(&str, JsonValue)> = codes
        .iter()
        .map(|(path, code)| (path.as_str(), code.clone()))
        .collect();
    planted.push(("/ok", yes()));
    planted.push(("/missed", JsonValue::Int(0)));
    Script {
        name: "trust-base-profile".to_owned(),
        description: "ADR-SUB-12: the recorded boundaries of the main and ingest closures equal the ones in the sources that would be compiled, and the lab build is the shipped build. Dropping, adding, changing or swapping any part of the record, changing any one dimension of the lab build, and bringing the ingest closure's older runtime into main (KILL-SUB-1), is refused".to_owned(),
        world_id: "sim-trust-base-profile-001".to_owned(),
        seed: 98,
        steps: vec![
            step("trust-base", &["check-trust-base"], &[("/ok", yes())]),
            step("trust-base-planted", &["check-trust-base", "--planted"], &planted),
            step("profile", &["check-profile"], &[("/ok", yes())]),
            step(
                "profile-planted",
                &["check-profile", "--planted"],
                &[
                    ("/ok", yes()),
                    ("/planted", JsonValue::Int(10)),
                    ("/missed", JsonValue::Int(0)),
                    ("/second_runtime/planted", JsonValue::Int(4)),
                    ("/second_runtime/fallback", JsonValue::str("UA-FSQL-1")),
                ],
            ),
            Step::new(
                "neg-usage",
                ["xtask", "check-trust-base", "--unknown"].map(ToOwned::to_owned).to_vec(),
                Expect::ok().with_exit(2),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(name: &str) -> ClosureTrust {
        let d = |label: &str| Digest32::blake3(format!("{name}:{label}").as_bytes());
        let rows = |label: &str| {
            [
                (format!("alpha{name} 1.0.0"), d(label)),
                ("beta-x 2.1.0+wasi".to_owned(), d("b")),
            ]
            .into()
        };
        let names = |label: &str| [format!("{label} 0.1.0"), "beta-x 2.1.0+wasi".to_owned()].into();
        ClosureTrust {
            closure: name.to_owned(),
            toolchain: "nightly-2026-08-31".to_owned(),
            lock: d("lock"),
            packages: 7,
            capsules: [
                (format!("alpha{name} 1.0.0"), ("unsafe".to_owned(), d("c"))),
                ("psm 0.1.0".to_owned(), ("native".to_owned(), d("n"))),
            ]
            .into(),
            build_scripts: rows("s"),
            platform: rows("p"),
            clocks: names("clock"),
            entropy: names("entropy"),
            threads: names("thread"),
            lifetimes: names("life"),
            profile: Profile {
                features: d("f"),
                panic: "unwind".to_owned(),
                opt_level: "0".to_owned(),
                target: "x86_64-unknown-linux-gnu".to_owned(),
                allocator: "system".to_owned(),
            },
        }
    }
    fn both() -> Vec<ClosureTrust> {
        CLOSURES.map(sample).to_vec()
    }

    #[test]
    fn an_inventory_has_one_spelling_and_reads_back_whole() {
        let text = encode(&both());
        let back = decode(&text).expect("reads back");
        assert_eq!(back, both());
        assert_eq!(encode(&back), text);
    }

    #[test]
    fn every_other_spelling_is_refused() {
        let good = encode(&both());
        let stale = |from: &str, to: &str| {
            assert!(good.contains(from), "{from}");
            good.replacen(from, to, 1)
        };
        // The same text with its digest made right again, so that only the defect itself can refuse.
        let resealed = |text: String| {
            let digest = |t: &str| {
                parse_toml(t)
                    .ok()
                    .map(|doc| canonical_digest(&doc).to_hex())
            };
            let old = digest(&good).expect("digest");
            digest(&text).map_or(text.clone(), |new| text.replacen(&old, &new, 1))
        };
        for (what, text) in [
            ("a stale digest", stale("packages = 7", "packages = 8")),
            (
                "an unknown key",
                resealed(stale("packages = 7", "packages = 7\nextra = 1")),
            ),
            ("a missing key", resealed(stale("packages = 7\n", ""))),
            ("a comment", stale("[meta]", "# note\n[meta]")),
            (
                "an unknown kind",
                resealed(stale("kind = \"unsafe\"", "kind = \"safe\"")),
            ),
            (
                "a duplicate name",
                resealed(stale(
                    "  \"beta-x 2.1.0+wasi\",\n",
                    "  \"beta-x 2.1.0+wasi\",\n  \"beta-x 2.1.0+wasi\",\n",
                )),
            ),
            (
                "a name without a version",
                resealed(stale("\"beta-x 2.1.0+wasi\",", "\"beta-x\",")),
            ),
            ("a short digest", stale("lock = \"", "lock = \"0")),
            (
                "a wrong type",
                resealed(stale("packages = 7", "packages = \"7\"")),
            ),
            ("a lost closure", encode(&both()[..1])),
            (
                "closures out of order",
                encode(&[sample("main"), sample("ingest")]),
            ),
            ("a closure twice", encode(&[sample("main"), sample("main")])),
            ("no newline at the end", good.trim_end().to_owned()),
            ("too many bytes", format!("{good}{}", " ".repeat(MAX_BYTES))),
            ("nothing", String::new()),
        ] {
            let refused = decode(&text).expect_err(what);
            assert_eq!((refused.code, refused.exit), (526, 8), "{what}");
        }
    }

    #[test]
    fn no_altered_byte_passes() {
        let good = encode(&both());
        for at in (0..good.len()).filter(|&i| good.is_char_boundary(i)) {
            let end = (at + 1..=good.len())
                .find(|&i| good.is_char_boundary(i))
                .expect("boundary");
            for with in ["", "0"] {
                if &good[at..end] != with {
                    let text = format!("{}{with}{}", &good[..at], &good[end..]);
                    assert!(
                        decode(&text).is_err() || text == good,
                        "byte {at} as {with:?}"
                    );
                }
            }
        }
    }

    /// A seeded xorshift stream, so every failing case can be replayed from its round.
    struct Rng(u64);

    impl Rng {
        fn step(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: usize) -> usize {
            usize::try_from(self.step() % (n as u64)).expect("small")
        }
        fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
            from[self.below(from.len())]
        }
        fn digest(&mut self) -> Digest32 {
            Digest32::blake3(&self.step().to_le_bytes())
        }
        fn package(&mut self) -> String {
            let name = self.pick(&["psm", "ring", "zstd-sys", "libc", "blake3", "tokio_x", "a.b"]);
            let suffix = self.pick(&["", "+wasi", "-rc.1", "+git.7"]);
            format!("{name}{} {}.{}.{}{suffix}", self.below(9), self.below(4), self.below(30), self.below(9))
        }
        /// Text a field may hold. Hostile text tries to close the string and write keys of its own.
        fn text(&mut self, hostile: bool, plain: &[&str]) -> String {
            if hostile && self.below(3) == 0 {
                let tricks = [
                    "x\", packages = 9, y = \"",
                    "a\nlock = \"00\"",
                    "\\u0041",
                    "# comment",
                    "]\n[[closure]]",
                    "é",
                    "",
                    "\t",
                ];
                format!("{}{}", self.pick(plain), self.pick(&tricks))
            } else {
                self.pick(plain).to_owned()
            }
        }
        fn inventory(&mut self, hostile: bool) -> Vec<ClosureTrust> {
            CLOSURES
                .map(|closure| {
                    let mut names = |n: usize| (0..n).map(|_| self.package()).collect::<BTreeSet<_>>();
                    let (clocks, entropy, threads, lifetimes) = (names(3), names(2), names(4), names(2));
                    let rows = |rng: &mut Self, n: usize| {
                        (0..n).map(|_| (rng.package(), rng.digest())).collect::<BTreeMap<_, _>>()
                    };
                    let (scripts, calls) = (self.below(4), self.below(3));
                    let build_scripts = rows(self, scripts);
                    let platform = rows(self, calls);
                    let capsules = (0..self.below(4))
                        .map(|_| {
                            let kind = self.pick(&["native", "unsafe"]).to_owned();
                            (self.package(), (kind, self.digest()))
                        })
                        .collect();
                    ClosureTrust {
                        closure: closure.to_owned(),
                        toolchain: self.text(hostile, &["nightly-2026-08-31", "1.92.0"]),
                        lock: self.digest(),
                        packages: self.below(500),
                        capsules,
                        build_scripts,
                        platform,
                        clocks,
                        entropy,
                        threads,
                        lifetimes,
                        profile: Profile {
                            features: self.digest(),
                            panic: self.text(hostile, &["unwind", "abort"]),
                            opt_level: self.text(hostile, &["0", "3", "s"]),
                            target: self.text(hostile, &["x86_64-unknown-linux-gnu", "wasm32-wasip1"]),
                            allocator: self.text(hostile, &["system", "mimalloc"]),
                        },
                    }
                })
                .to_vec()
        }
        /// One to three structural edits of a canonical text.
        fn mutate(&mut self, good: &str) -> String {
            let mut text = good.as_bytes().to_vec();
            for _ in 0..=self.below(3) {
                if text.is_empty() {
                    break;
                }
                let at = self.below(text.len());
                match self.below(11) {
                    0 => text[at] ^= 1 << self.below(7),
                    1 => text.insert(at, *b"0 \"=,[]#\nx".get(self.below(10)).expect("byte")),
                    2 => {
                        text.remove(at);
                    }
                    3 => text.truncate(at),
                    4 => text[at..].iter_mut().take(8).for_each(u8::make_ascii_uppercase),
                    5 => {
                        if let Some(d) = text[at..].iter_mut().find(|b| b.is_ascii_digit()) {
                            *d = if *d == b'9' { b'0' } else { *d + 1 };
                        }
                    }
                    6 => drop(text.splice(at..at, [b'7'; 4096])),
                    kind => {
                        let s = String::from_utf8_lossy(&text).into_owned();
                        let mut lines: Vec<&str> = s.split_inclusive('\n').collect();
                        let (i, j) = (self.below(lines.len()), self.below(lines.len()));
                        match kind {
                            7 => lines.swap(i, j),
                            8 => lines.insert(i, lines[j]),
                            9 => {
                                lines.remove(i);
                            }
                            _ => {
                                let moved = lines.remove(i);
                                lines.insert(j.min(lines.len()), moved);
                            }
                        }
                        text = lines.concat().into_bytes();
                    }
                }
            }
            String::from_utf8_lossy(&text).into_owned()
        }
    }

    /// The same text with its `[meta]` digest made right again when it still parses, so that only the
    /// canonical spelling can refuse it.
    fn reseal(good: &str, text: &str) -> String {
        let digest = |t: &str| parse_toml(t).ok().map(|doc| canonical_digest(&doc).to_hex());
        match (digest(good), digest(text)) {
            (Some(old), Some(new)) => text.replacen(&old, &new, 1),
            _ => text.to_owned(),
        }
    }

    /// `fuzz:fmt-trustbase-1`. Seeded inventories read back whole in their one spelling. Inventories
    /// with hostile text either read back the same or refuse; none is read as another. Seeded
    /// structural mutants, raw and resealed, never panic, refuse only with 526, and are read only when
    /// they are the canonical spelling of what they decode to.
    #[test]
    fn fuzz_fmt_trustbase_1_mutants_refuse_or_read_back_canonical() {
        const ROUNDS: usize = 1_500;
        let mut rng = Rng(0x7472_7573_7462_6173);
        let (mut roundtrips, mut hostile_refused, mut refused, mut resealed_refused, mut variants) =
            (0, 0, 0, 0, 0);
        for round in 0..ROUNDS {
            let hostile = rng.inventory(true);
            match decode(&encode(&hostile)) {
                Ok(back) => assert_eq!(back, hostile, "round {round}: hostile text read as another"),
                Err(f) => {
                    assert_eq!((f.code, f.exit), (526, 8), "round {round}");
                    hostile_refused += 1;
                }
            }
            let inventory = rng.inventory(false);
            let good = encode(&inventory);
            assert_eq!(decode(&good).as_ref(), Ok(&inventory), "round {round}");
            assert_eq!(encode(&decode(&good).expect("reads")), good);
            roundtrips += 1;
            let raw = rng.mutate(&good);
            for (sealed, text) in [(false, raw.clone()), (true, reseal(&good, &raw))] {
                if text == good {
                    continue;
                }
                let outcome = std::panic::catch_unwind(|| decode(&text));
                assert!(outcome.is_ok(), "round {round}: the decoder panicked");
                match outcome {
                    Ok(Ok(back)) => {
                        assert_eq!(encode(&back), text, "round {round}: a non-canonical text was read");
                        assert_ne!(back, inventory, "round {round}");
                        variants += 1;
                    }
                    Ok(Err(f)) => {
                        assert_eq!((f.code, f.exit), (526, 8), "round {round}: {}", f.detail);
                        refused += 1;
                        resealed_refused += usize::from(sealed);
                    }
                    Err(_) => {}
                }
            }
        }
        assert_eq!(roundtrips, ROUNDS);
        assert!(refused >= ROUNDS, "{refused} refusals");
        assert!(resealed_refused >= ROUNDS / 2, "{resealed_refused} resealed refusals");
        assert!(variants > 0, "no mutant was a different valid inventory");
        assert!(hostile_refused > 0, "no hostile text was tried");
    }

    /// Nothing observed, nothing passes. With no closure to read, every mode of both commands refuses
    /// 513 (exit 6), and `--write` leaves no registry behind. A registry that reads back does not
    /// change that.
    #[test]
    fn a_closure_that_cannot_be_observed_fails_closed() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "fdcare-unobserved-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("scratch root");
        let registry = root.join(TRUST_BASE_REGISTRY);
        let refused = |(exit, stdout, stderr): (i32, String, String), what: &str| {
            assert_eq!(exit, 6, "{what}: {stdout}");
            assert!(
                stdout.contains("\"refusal_code\":\"FDCARE-REF-513\""),
                "{what}: {stdout}"
            );
            assert!(!stdout.contains("[[closure]]"), "{what} printed an inventory");
            assert!(stderr.starts_with("FDCARE-REF-513 "), "{what}: {stderr}");
        };
        let flag = |f: &str| vec![f.to_owned()];
        for mode in [vec![], flag("--write"), flag("--print"), flag("--planted")] {
            refused(check_trust_base(&mode, &root), &format!("check-trust-base {mode:?}"));
            assert!(!registry.exists(), "{mode:?} wrote a registry");
        }
        std::fs::create_dir_all(registry.parent().expect("registries")).expect("registries");
        std::fs::write(&registry, encode(&both())).expect("registry");
        assert_eq!(
            read_registry_and_digest(&root),
            Ok((both(), Digest32::blake3(encode(&both()).as_bytes())))
        );
        refused(check_trust_base(&[], &root), "check-trust-base with a registry");
        for mode in [vec![], flag("--planted")] {
            refused(check_profile(&mode, &root), &format!("check-profile {mode:?}"));
        }
        assert_eq!(std::fs::read_to_string(&registry).ok(), Some(encode(&both())));
    }

    #[test]
    fn each_planted_defect_is_refused_with_its_own_code() {
        let seen = both();
        assert_eq!(against(&seen, &seen), []);
        for (name, bad) in one_defect_each(&seen) {
            let found = against(&bad, &seen);
            let expected = if name.starts_with("unlisted") || name == "swapped-closures" {
                512
            } else {
                513
            };
            assert_eq!(
                found.iter().map(|f| f.code).min(),
                Some(expected),
                "{name}: {found:?}"
            );
            assert_eq!(
                verdict("x", "", &found).0,
                if expected == 512 { 8 } else { 6 }
            );
        }
    }

    #[test]
    fn a_lab_build_that_differs_in_any_way_is_refused_512() {
        let recorded = both();
        let builds: Vec<Builds> = recorded
            .iter()
            .map(|r| Builds {
                closure: r.closure.clone(),
                lab: Profile {
                    // The lab links more, so its own feature set may differ as a whole.
                    features: Digest32::blake3(b"lab"),
                    ..r.profile.clone()
                },
                shipped: r.profile.clone(),
                shared_packages: 5,
                differing: Vec::new(),
            })
            .collect();
        for (b, r) in builds.iter().zip(&recorded) {
            assert_eq!(check_builds(b, r), []);
        }
        assert_eq!(one_dimension_at_a_time(&builds, &recorded), [""; 0]);
        // A shipped build that is not the recorded one is refused too.
        let mut other = recorded[1].clone();
        other.profile.features = Digest32::blake3(b"other");
        assert_eq!(check_builds(&builds[1], &other)[0].code, 512);
    }

    /// The digest both commands print names their inputs: it is the same for the same registry bytes and the same
    /// observation, and changes with the registry, with any recorded part of a closure, and with each dimension of a
    /// build that `check-profile` compares.
    #[test]
    fn the_inputs_digest_follows_the_registry_and_what_was_observed() {
        let registry = Digest32::blake3(encode(&both()).as_bytes());
        let digest = inputs_digest(&registry, &encode(&both()));
        assert!(crate::e2e::log::is_hex64(&digest), "{digest}");
        assert_eq!(digest, inputs_digest(&registry, &encode(&both())));
        assert_ne!(
            digest,
            inputs_digest(&Digest32::blake3(b"another registry"), &encode(&both()))
        );
        for (name, bad) in one_defect_each(&both()) {
            assert_ne!(digest, inputs_digest(&registry, &encode(&bad)), "{name}");
        }

        let recorded = both();
        let builds: Vec<Builds> = recorded
            .iter()
            .map(|r| Builds {
                closure: r.closure.clone(),
                lab: r.profile.clone(),
                shipped: r.profile.clone(),
                shared_packages: 5,
                differing: Vec::new(),
            })
            .collect();
        let text = builds_text(&builds);
        for (what, change) in DIMENSIONS {
            let mut other: Vec<Builds> = builds
                .iter()
                .map(|b| Builds {
                    closure: b.closure.clone(),
                    lab: b.lab.clone(),
                    shipped: b.shipped.clone(),
                    shared_packages: b.shared_packages,
                    differing: b.differing.clone(),
                })
                .collect();
            change(&mut other[1]);
            assert_ne!(text, builds_text(&other), "{what}");
        }
    }
}
