//! Who may move the active milestone (plan §39.1, BD-064): the owner, by a record that this
//! repository cannot forge.
//!
//! `registries/allowlist.toml` and `registries/verbs.toml` say what a milestone contains, and an
//! agent can rewrite both together. A milestone after M0 is therefore in force only while each
//! earlier one has an exit record that admits its successor. The record is a file of the machine's
//! administrator, by the rule the forecast resolver applies to operator captures: root owns the file
//! and every directory above it, and this process cannot write it. It pins both allowlist rows and
//! the evidence bundle by digest, so a change to any of them after the decision ends the admission.
//!
//! [`prepare`] fills in the digests for the owner. What it prints says `prepared`, and that admits
//! nothing.

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{Milestone, RowStatus, TomlValue, parse_toml};
use fdcare_core::time::CivilDate;

use super::{MilestoneAllowlist, ParsedAllowlist, parse_allowlist_file};
use crate::evidence;
use crate::workspace::CheckFailure;

const MILESTONES: [Milestone; 5] = [
    Milestone::M0,
    Milestone::M1,
    Milestone::M2,
    Milestone::M3,
    Milestone::M4,
];

/// `/etc` is itself a link on macOS, and no component of the path may be one.
#[cfg(target_os = "macos")]
const OWNER_EXITS: &str = "/private/etc/fdcare/exits";
#[cfg(not(target_os = "macos"))]
const OWNER_EXITS: &str = "/etc/fdcare/exits";

/// In order, because the parsed table is.
const KEYS: [&str; 10] = [
    "admits",
    "bundle",
    "date",
    "decision",
    "from_row",
    "lead",
    "milestone",
    "open_sev0",
    "owner",
    "to_row",
];

/// The milestone in force, and the exits by which it came to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Admission {
    pub effective: Milestone,
    pub exits: Vec<Milestone>,
}

/// The identity of an allowlist row: all of it but its status, which the transition itself changes.
pub(crate) fn row_identity(row: &MilestoneAllowlist) -> Digest32 {
    Digest32::blake3(
        format!(
            "fdcare:allowlist-row:v1\n{:?}\n{}\n{}\n{:?}\n{:?}\n{:?}\n{:?}\n",
            row.id,
            row.milestone.as_str(),
            row.verb_ceiling.as_str(),
            row.max_main_crates,
            row.crates,
            row.bins,
            row.never_shipped_bins,
        )
        .as_bytes(),
    )
}

pub(crate) fn bundle_path(milestone: Milestone) -> String {
    format!("evidence/{}.toml", milestone.as_str())
}

/// What an exit record pins.
struct Pins {
    ended: Milestone,
    next: Milestone,
    from_row: String,
    to_row: String,
    bundle: String,
}

fn successor(milestone: Milestone) -> Option<Milestone> {
    MILESTONES.into_iter().find(|next| *next > milestone)
}

fn pins(
    repo_root: &Path,
    parsed: &ParsedAllowlist,
    ended: Milestone,
) -> Result<(Pins, String), String> {
    let next = successor(ended).ok_or("no milestone follows the last")?;
    let row = |milestone: Milestone| {
        let mut rows = parsed
            .milestones
            .iter()
            .filter(|row| row.milestone == milestone);
        match (rows.next(), rows.next()) {
            (Some(row), None) => Ok(row_identity(row).to_hex()),
            _ => Err(format!(
                "the allowlist needs exactly one {} row",
                milestone.as_str()
            )),
        }
    };
    let path = bundle_path(ended);
    let bundle = fs::read_to_string(repo_root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
    let pins = Pins {
        ended,
        next,
        from_row: row(ended)?,
        to_row: row(next)?,
        bundle: Digest32::blake3(bundle.as_bytes()).to_hex(),
    };
    Ok((pins, bundle))
}

/// Read one exit record against what the tree holds now.
fn read_record(bytes: &[u8], pins: &Pins) -> Result<(), String> {
    let doc = std::str::from_utf8(bytes)
        .map_err(|_| "it is not text".to_owned())
        .and_then(|text| parse_toml(text).map_err(|e| e.to_string()))?;
    let exit = doc
        .get("exit")
        .and_then(TomlValue::as_table)
        .filter(|exit| doc.root.len() == 1 && exit.keys().eq(KEYS.iter()))
        .ok_or_else(|| format!("it must hold one [exit] table with exactly {KEYS:?}"))?;
    let text = |key: &str| {
        exit[key]
            .as_str()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("it names no {key}"))
    };
    for who in ["owner", "lead"] {
        text(who)?;
    }
    for (key, wanted, otherwise) in [
        ("decision", "ratified", "the owner has not ratified it"),
        (
            "milestone",
            pins.ended.as_str(),
            "it ends another milestone",
        ),
        (
            "admits",
            pins.next.as_str(),
            "it admits another milestone than the next one",
        ),
        (
            "from_row",
            &pins.from_row,
            "the ended milestone's row is not the one it names",
        ),
        (
            "to_row",
            &pins.to_row,
            "the admitted row is not the one it names",
        ),
        (
            "bundle",
            &pins.bundle,
            "the evidence bundle is not the one it names",
        ),
    ] {
        if text(key)? != wanted {
            return Err(otherwise.to_owned());
        }
    }
    let date = text("date")?;
    if !matches!(civil_date(date), Some(day) if day.to_string() == date) {
        return Err("it carries no date".to_owned());
    }
    match exit["open_sev0"].as_array() {
        Some([]) => Ok(()),
        Some(_) => Err("a Sev-0 stop is open".to_owned()),
        None => Err("it does not say which Sev-0 stops are open".to_owned()),
    }
}

pub(crate) fn civil_date(text: &str) -> Option<CivilDate> {
    let mut parts = text.splitn(3, '-');
    CivilDate::new(
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    )
    .ok()
}

/// Is the allowlist's active milestone in force? `record_of` finds the exit record of a milestone;
/// outside an isolated test it is [`owner_record`].
///
/// The structure of the active row is [`super::check_allowlist_full`]'s matter, and confers nothing.
pub(crate) fn check(
    repo_root: &Path,
    parsed: &ParsedAllowlist,
    record_of: &dyn Fn(Milestone) -> Result<Vec<u8>, String>,
) -> Result<Admission, Vec<CheckFailure>> {
    let active = parsed.active_milestone;
    let mut failures = Vec::new();
    let in_force: Vec<&MilestoneAllowlist> = parsed
        .milestones
        .iter()
        .filter(|row| row.status == RowStatus::Active)
        .collect();
    match in_force[..] {
        [row] if row.milestone == active => {
            if row.verb_ceiling != active {
                failures.push(format!(
                    "the {} row admits verbs up to {}",
                    active.as_str(),
                    row.verb_ceiling.as_str()
                ));
            }
        }
        _ => failures.push(format!(
            "exactly one milestone row may be active, and it must be {}",
            active.as_str()
        )),
    }
    let mut exits = Vec::new();
    for ended in MILESTONES.into_iter().filter(|m| *m < active) {
        let admitted = pins(repo_root, parsed, ended).and_then(|(pins, bundle)| {
            read_record(&record_of(ended)?, &pins)?;
            evidence::exit_ready(&bundle, ended.as_str())
        });
        match admitted {
            Ok(()) => exits.push(ended),
            Err(why) => failures.push(format!(
                "{} is not in force: exit record of {}: {why}",
                active.as_str(),
                ended.as_str()
            )),
        }
    }
    if failures.is_empty() {
        Ok(Admission {
            effective: active,
            exits,
        })
    } else {
        Err(failures
            .into_iter()
            .map(CheckFailure::not_on_allowlist)
            .collect())
    }
}

/// The owner's exit record of one milestone, from this machine's administrator.
pub(crate) fn owner_record(milestone: Milestone) -> Result<Vec<u8>, String> {
    owner_file(&PathBuf::from(OWNER_EXITS).join(format!("{}.toml", milestone.as_str())))
}

/// Read a file only if this process could not have written it: root owns it and every directory
/// above it, nobody else may write any of them, and opening it for writing fails.
#[cfg(unix)]
pub(crate) fn owner_file(path: &Path) -> Result<Vec<u8>, String> {
    use std::io::{ErrorKind, Read};
    use std::os::unix::fs::MetadataExt;

    const LIMIT: u64 = 64 * 1024;
    let mut entry = None;
    for (above, component) in path.ancestors().enumerate() {
        let meta =
            fs::symlink_metadata(component).map_err(|e| format!("{}: {e}", component.display()))?;
        let kind = if above == 0 {
            meta.is_file()
        } else {
            meta.is_dir()
        };
        if meta.uid() != 0 || meta.mode() & 0o022 != 0 || !kind {
            return Err(format!(
                "{} is not the administrator's alone",
                component.display()
            ));
        }
        entry.get_or_insert(meta);
    }
    let entry = entry.ok_or("an empty path")?;
    // In a user namespace a caller's own file can look like root's.
    #[cfg(target_os = "linux")]
    if !fs::read_to_string("/proc/self/uid_map")
        .is_ok_and(|map| map.split_whitespace().eq(["0", "0", "4294967295"]))
    {
        return Err("this process runs in a user namespace".to_owned());
    }
    match fs::OpenOptions::new().write(true).open(path) {
        Err(e)
            if matches!(
                e.kind(),
                ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem
            ) => {}
        _ => return Err(format!("this process may write {}", path.display())),
    }
    let file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let opened = file.metadata().map_err(|e| e.to_string())?;
    if (opened.dev(), opened.ino()) != (entry.dev(), entry.ino()) || opened.len() > LIMIT {
        return Err(format!("{} changed or is too large", path.display()));
    }
    let mut bytes = Vec::new();
    file.take(LIMIT)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

#[cfg(not(unix))]
pub(crate) fn owner_file(path: &Path) -> Result<Vec<u8>, String> {
    Err(format!(
        "{}: ownership cannot be read on this system",
        path.display()
    ))
}

/// The text of an exit record of `ended` as the tree stands.
pub(crate) fn record(
    repo_root: &Path,
    parsed: &ParsedAllowlist,
    ended: Milestone,
    [decision, owner, lead, date]: [&str; 4],
) -> Result<String, String> {
    let (pins, _) = pins(repo_root, parsed, ended)?;
    Ok(format!(
        "[exit]\nmilestone = \"{}\"\nadmits = \"{}\"\ndecision = \"{decision}\"\nowner = \"{owner}\"\nlead = \"{lead}\"\ndate = \"{date}\"\nfrom_row = \"{}\"\nto_row = \"{}\"\nbundle = \"{}\"\nopen_sev0 = []\n",
        pins.ended.as_str(),
        pins.next.as_str(),
        pins.from_row,
        pins.to_row,
        pins.bundle,
    ))
}

/// `xtask prepare-exit`: the exit record of the active milestone, for the owner to decide on.
///
/// It is printed only when the evidence bundle verifies against this tree and leaves no criterion
/// open.
pub fn prepare(repo_root: &Path) -> (i32, String, String) {
    let refuse = |failures: Vec<CheckFailure>| {
        let text: String = failures.iter().map(|f| format!("{f}\n")).collect();
        (8, String::new(), text)
    };
    let parsed = match parse_allowlist_file(repo_root) {
        Ok(parsed) => parsed,
        Err(failures) => return refuse(failures),
    };
    let ended = parsed.active_milestone;
    let path = bundle_path(ended);
    let report = evidence::verify(repo_root, &path);
    let mut open: Vec<String> = report
        .violations
        .iter()
        .map(|v| format!("{path}: {}: {}", v.path, v.detail))
        .collect();
    for criterion in &report.criteria {
        open.extend(
            criterion
                .missing
                .iter()
                .map(|gap| format!("{}: {gap}", criterion.id)),
        );
    }
    if let Err(failures) = check(repo_root, &parsed, &owner_record) {
        open.extend(failures.into_iter().map(|f| f.detail));
    }
    let text = record(repo_root, &parsed, ended, ["prepared", "", "", ""]);
    match text {
        Ok(text) if open.is_empty() => (
            0,
            format!(
                "# Prepared, not performed. The owner fills in owner, lead and date, changes the decision to\n# \"ratified\", and an administrator installs the file, mode 0644, as\n# {OWNER_EXITS}/{}.toml\n{text}",
                ended.as_str()
            ),
            String::new(),
        ),
        text => {
            open.extend(text.err());
            refuse(
                open.into_iter()
                    .map(CheckFailure::not_on_allowlist)
                    .collect(),
            )
        }
    }
}
