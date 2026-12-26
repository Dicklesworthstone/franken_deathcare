//! A digest of the data `fdcare` keeps, taken before and after one command, so that a harness can
//! show from the trace alone that a read left it as it was.

use fdcare_core::ids::Digest32;
use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

/// The variables naming data that commands read and that `forecast register`, `forecast resolve`
/// and the importers change. The session file of `world open` is the reader's own binding, and
/// `data verify-firewall --out` must name a file outside these roots, so neither is counted.
pub(crate) const STATE_ROOTS: [&str; 5] = [
    "FDCARE_STORE_ROOT",
    "FDCARE_INGEST_ROOT",
    "FDCARE_ATLAS_ROOT",
    "FDCARE_LAW_SNAPSHOT_ROOT",
    "FDCARE_WORLD_CATALOG",
];

/// Sandboxes hold a few megabytes. Past this a harness has pointed `fdcare` at real data, and the
/// digest would cost more than the command it frames.
const MAX_BYTES: u64 = 64 << 20;
const MAX_ENTRIES: usize = 20_000;

/// A BLAKE3 digest under `key` of each root `lookup` names: every file by path and content, every
/// directory by path, every link by its target, which is not followed. Times and modes are not data.
/// `None` when something under a root cannot be read, or the roots hold more than 64 MiB or
/// 20 000 entries.
pub(crate) fn state_digest(key: &str, lookup: impl Fn(&str) -> Option<OsString>) -> Option<String> {
    digest_within(key, lookup, MAX_BYTES, MAX_ENTRIES)
}

/// [`state_digest`] of the roots this process was given.
pub(crate) fn of_process(key: &str) -> Option<String> {
    state_digest(key, process_var)
}

fn process_var(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

struct Budget {
    bytes: u64,
    entries: usize,
}

fn digest_within(
    key: &str,
    lookup: impl Fn(&str) -> Option<OsString>,
    bytes: u64,
    entries: usize,
) -> Option<String> {
    let mut listing = Vec::new();
    let mut budget = Budget { bytes, entries };
    for name in STATE_ROOTS {
        field(&mut listing, name.as_bytes());
        match lookup(name).filter(|root| !root.is_empty()) {
            None => field(&mut listing, b"unset"),
            Some(root) => {
                field(&mut listing, b"set");
                // A root that is a link is read where it leads; links under it are not followed.
                let root = fs::canonicalize(&root).unwrap_or_else(|_| root.into());
                walk(&root, &[], &mut listing, &mut budget)?;
            }
        }
    }
    let key = Digest32::blake3(key.as_bytes());
    Some(Digest32::blake3_keyed(key.as_bytes(), &listing).to_hex())
}

/// Every field carries its length, so no two trees list the same bytes.
fn field(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn walk(path: &Path, relative: &[u8], out: &mut Vec<u8>, budget: &mut Budget) -> Option<()> {
    budget.entries = budget.entries.checked_sub(1)?;
    field(out, relative);
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            field(out, b"absent");
            return Some(());
        }
        Err(_) => return None,
    };
    let kind = meta.file_type();
    if kind.is_symlink() {
        field(out, b"link");
        field(
            out,
            fs::read_link(path).ok()?.as_os_str().as_encoded_bytes(),
        );
    } else if kind.is_file() {
        budget.bytes = budget.bytes.checked_sub(meta.len())?;
        let bytes = fs::read(path).ok()?;
        // It may have grown since it was measured.
        if bytes.len() as u64 > meta.len() {
            budget.bytes = budget.bytes.checked_sub(bytes.len() as u64 - meta.len())?;
        }
        field(out, b"file");
        field(out, Digest32::blake3(&bytes).as_bytes());
    } else if kind.is_dir() {
        field(out, b"dir");
        let mut names = fs::read_dir(path)
            .ok()?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        names.sort();
        for name in names {
            let mut child = relative.to_vec();
            child.push(b'/');
            child.extend_from_slice(name.as_encoded_bytes());
            walk(&path.join(&name), &child, out, budget)?;
        }
    } else {
        field(out, b"other");
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn fresh(name: &str) -> PathBuf {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp/state-digest")
            .join(format!(
                "{name}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        fs::create_dir_all(root.join("ledger/cell")).unwrap();
        fs::write(root.join("ledger/cell/log"), b"one record").unwrap();
        fs::write(root.join("ledger/cas.lock"), b"").unwrap();
        fs::write(root.join("catalog.toml"), b"[[world]]\n").unwrap();
        root
    }

    fn roots(root: &Path) -> BTreeMap<&'static str, OsString> {
        BTreeMap::from([
            ("FDCARE_STORE_ROOT", root.join("ledger").into_os_string()),
            (
                "FDCARE_WORLD_CATALOG",
                root.join("catalog.toml").into_os_string(),
            ),
        ])
    }

    fn digest(vars: &BTreeMap<&'static str, OsString>) -> Option<String> {
        state_digest("sim-harness", |name| vars.get(name).cloned())
    }

    #[test]
    fn the_same_data_has_the_same_digest_and_a_rewrite_of_the_same_bytes_changes_nothing() {
        let root = fresh("same");
        let vars = roots(&root);
        let first = digest(&vars).unwrap();
        assert_eq!(first.len(), 64);
        assert!(first.bytes().all(|b| b.is_ascii_hexdigit()));
        fs::write(root.join("ledger/cell/log"), b"one record").unwrap();
        let file = fs::File::options()
            .write(true)
            .open(root.join("catalog.toml"))
            .unwrap();
        file.set_modified(std::time::SystemTime::UNIX_EPOCH)
            .unwrap();
        assert_eq!(digest(&vars).unwrap(), first);
        assert_ne!(
            state_digest("another key", |name| vars.get(name).cloned()).unwrap(),
            first
        );
    }

    #[test]
    fn a_write_anywhere_under_a_root_changes_the_digest() {
        let root = fresh("write");
        let vars = roots(&root);
        let mut seen = vec![digest(&vars).unwrap()];
        let mut changed = |change: &dyn Fn()| {
            change();
            let now = digest(&vars).unwrap();
            assert!(!seen.contains(&now), "{seen:?}");
            seen.push(now);
        };
        changed(&|| fs::write(root.join("ledger/cell/log"), b"one record, two").unwrap());
        changed(&|| fs::write(root.join("ledger/cell/log.tmp"), b"").unwrap());
        changed(&|| {
            fs::rename(
                root.join("ledger/cell/log.tmp"),
                root.join("ledger/cell/log2"),
            )
            .unwrap()
        });
        changed(&|| fs::create_dir(root.join("ledger/cell/empty")).unwrap());
        changed(&|| fs::write(root.join("catalog.toml"), b"[[world]]\nid = 1\n").unwrap());
        changed(&|| fs::remove_file(root.join("ledger/cell/log2")).unwrap());
    }

    #[test]
    fn each_root_counts_by_name_whether_unset_missing_or_present() {
        let root = fresh("roots");
        let mut vars = roots(&root);
        let present = digest(&vars).unwrap();
        vars.insert("FDCARE_INGEST_ROOT", root.join("ingest").into_os_string());
        let missing = digest(&vars).unwrap();
        fs::create_dir(root.join("ingest")).unwrap();
        let created = digest(&vars).unwrap();
        vars.insert("FDCARE_INGEST_ROOT", OsString::new());
        assert_eq!(
            digest(&vars).unwrap(),
            present,
            "an empty variable is unset"
        );
        assert_ne!(present, missing);
        assert_ne!(missing, created);
        // The same tree under another variable is other data.
        let swapped = BTreeMap::from([("FDCARE_ATLAS_ROOT", root.join("ledger").into_os_string())]);
        let store = BTreeMap::from([("FDCARE_STORE_ROOT", root.join("ledger").into_os_string())]);
        assert_ne!(digest(&swapped).unwrap(), digest(&store).unwrap());
    }

    #[test]
    fn a_link_counts_by_its_target_and_is_not_followed() {
        let root = fresh("link");
        let vars = roots(&root);
        fs::write(root.join("outside"), b"elsewhere").unwrap();
        std::os::unix::fs::symlink(root.join("outside"), root.join("ledger/link")).unwrap();
        let linked = digest(&vars).unwrap();
        fs::write(root.join("outside"), b"changed elsewhere").unwrap();
        assert_eq!(digest(&vars).unwrap(), linked);
        fs::remove_file(root.join("ledger/link")).unwrap();
        std::os::unix::fs::symlink(root.join("catalog.toml"), root.join("ledger/link")).unwrap();
        assert_ne!(digest(&vars).unwrap(), linked);
        // A root named through a link is read where it leads.
        std::os::unix::fs::symlink(root.join("ledger"), root.join("store")).unwrap();
        let through = BTreeMap::from([("FDCARE_STORE_ROOT", root.join("store").into_os_string())]);
        let before = digest(&through).unwrap();
        fs::write(root.join("ledger/cell/log"), b"one record, then another").unwrap();
        assert_ne!(digest(&through).unwrap(), before);
    }

    #[test]
    fn too_much_data_or_an_unreadable_file_has_no_digest() {
        use std::os::unix::fs::PermissionsExt;
        let root = fresh("limits");
        let vars = roots(&root);
        let lookup = |name: &str| vars.get(name).cloned();
        // ledger, its cas.lock (0 bytes), cell and cell/log (10), and catalog.toml (10): 20 bytes in 5 entries.
        assert!(digest_within("k", lookup, 20, 5).is_some());
        assert!(digest_within("k", lookup, 19, 5).is_none());
        assert!(digest_within("k", lookup, 20, 4).is_none());
        let log = root.join("ledger/cell/log");
        fs::set_permissions(&log, fs::Permissions::from_mode(0o000)).unwrap();
        let unreadable = fs::read(&log).is_err();
        let result = digest(&vars);
        fs::set_permissions(&log, fs::Permissions::from_mode(0o600)).unwrap();
        // A root user reads any file; then there is nothing to show.
        if unreadable {
            assert!(result.is_none());
        }
    }
}
