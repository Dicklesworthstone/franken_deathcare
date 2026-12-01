//! Bounded, checked filesystem operations for the explicitly provisioned store.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_ledger::ledger::LedgerRefusal;

static NEXT_FILE: AtomicU64 = AtomicU64::new(1);

pub(super) fn error(op: &'static str, e: impl std::fmt::Display) -> LedgerRefusal {
    LedgerRefusal::StoreIo {
        op,
        detail: e.to_string(),
    }
}

pub(super) fn directory(path: &Path) -> Result<(), LedgerRefusal> {
    let meta = fs::symlink_metadata(path).map_err(|e| error("directory", e))?;
    if !meta.file_type().is_dir() {
        return Err(error(
            "directory",
            "expected a real directory; symlinks are refused",
        ));
    }
    Ok(())
}

/// Refuse lexical escape and symlink ancestors. The containing filesystem remains
/// operator-controlled; this is not an openat/no-follow sandbox against a hostile owner.
pub(super) fn checked_root(path: &Path) -> Result<(), LedgerRefusal> {
    if !path.is_absolute() {
        return Err(error(
            "store_root",
            "store base must be an explicit absolute path",
        ));
    }
    let mut prefix = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir | Component::CurDir => {
                return Err(error("store_root", "relative path components are refused"));
            }
            _ => prefix.push(component.as_os_str()),
        }
        directory(&prefix)?;
    }
    Ok(())
}

pub(super) fn create_directory(path: &Path) -> Result<(), LedgerRefusal> {
    create_directory_raw(path).map_err(|e| error("create_directory", e))
}

fn create_directory_raw(path: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

pub(super) fn create_base(path: &Path) -> Result<(), LedgerRefusal> {
    if !path.is_absolute() {
        return Err(error(
            "store_root",
            "store base must be an explicit absolute path",
        ));
    }
    let mut prefix = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir | Component::CurDir => {
                return Err(error("store_root", "relative path components are refused"));
            }
            _ => prefix.push(component.as_os_str()),
        }
        match fs::symlink_metadata(&prefix) {
            Ok(meta) if meta.file_type().is_dir() => {}
            Ok(_) => {
                return Err(error(
                    "store_root",
                    "symlinks and non-directory ancestors are refused",
                ));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                match create_directory_raw(&prefix) {
                    Ok(()) => {}
                    // Independent partitions may provision under the same new
                    // ancestor concurrently. Only this exact race is accepted;
                    // the object must still be a real directory, not a symlink.
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        directory(&prefix)?;
                    }
                    Err(e) => return Err(error("create_directory", e)),
                }
                sync_directory(
                    prefix
                        .parent()
                        .ok_or_else(|| error("store_root", "missing parent"))?,
                )?;
            }
            Err(e) => return Err(error("store_root", e)),
        }
    }
    checked_root(path)
}

pub(super) fn regular(path: &Path) -> Result<bool, LedgerRefusal> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_file() => Ok(true),
        Ok(_) => Err(error(
            "regular_file",
            "symlinks and special files are refused",
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(error("regular_file", e)),
    }
}

pub(super) fn read(path: &Path, limit: usize) -> Result<Option<Vec<u8>>, LedgerRefusal> {
    if !regular(path)? {
        return Ok(None);
    }
    let file = File::open(path).map_err(|e| error("read", e))?;
    if file
        .metadata()
        .map_err(|e| error("read_metadata", e))?
        .len()
        > limit as u64
    {
        return Err(error(
            "read",
            "stored object exceeds its bounded format limit",
        ));
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| error("read", e))?;
    if bytes.len() > limit {
        return Err(error(
            "read",
            "stored object grew beyond its bounded format limit",
        ));
    }
    Ok(Some(bytes))
}

pub(super) fn required(path: &Path, limit: usize) -> Result<Vec<u8>, LedgerRefusal> {
    read(path, limit)?.ok_or_else(|| error("read", "required provisioned file is missing"))
}

pub(super) fn new_file(path: &Path) -> Result<File, LedgerRefusal> {
    let mut options = OpenOptions::new();
    options.write(true).read(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map_err(|e| error("create_file", e))
}

pub(super) fn existing_file(path: &Path, write: bool) -> Result<File, LedgerRefusal> {
    if !regular(path)? {
        return Err(error("open_file", "required provisioned file is missing"));
    }
    OpenOptions::new()
        .read(true)
        .write(write)
        .open(path)
        .map_err(|e| error("open_file", e))
}

pub(super) fn sync_file(path: &Path) -> Result<(), LedgerRefusal> {
    existing_file(path, true)?
        .sync_all()
        .map_err(|e| error("fsync_file", e))
}

pub(super) fn sync_directory(path: &Path) -> Result<(), LedgerRefusal> {
    directory(path)?;
    File::open(path)
        .and_then(|f| f.sync_all())
        .map_err(|e| error("fsync_directory", e))
}

pub(super) fn provision_file(path: &Path, bytes: &[u8]) -> Result<(), LedgerRefusal> {
    let mut file = new_file(path)?;
    file.write_all(bytes)
        .map_err(|e| error("provision_file", e))?;
    file.sync_all().map_err(|e| error("provision_file", e))
}

/// Publish a completely written and fsynced file in the same directory. The caller
/// holds the immutable cell/CAS lock inode; existing destination contents are
/// replaced only for mutable authenticated metadata, never for a CAS collision.
pub(super) fn publish(path: &Path, bytes: &[u8]) -> Result<(), LedgerRefusal> {
    let parent = path
        .parent()
        .ok_or_else(|| error("publish", "missing parent"))?;
    directory(parent)?;
    regular(path)?;
    let (temporary, mut file) = loop {
        let serial = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".pending-{}-{serial}", std::process::id()));
        match new_file(&candidate) {
            Ok(file) => break (candidate, file),
            Err(_) if candidate.exists() => continue,
            Err(e) => return Err(e),
        }
    };
    // On failure leave the uniquely named staging bytes for diagnosis; readers
    // never treat staging names as published data.
    file.write_all(bytes)
        .map_err(|e| error("publish_write", e))?;
    file.sync_all().map_err(|e| error("publish_fsync", e))?;
    drop(file);
    fs::rename(&temporary, path).map_err(|e| error("publish_rename", e))?;
    sync_directory(parent)
}

pub(super) fn append(path: &Path, bytes: &[u8], limit: usize) -> Result<(), LedgerRefusal> {
    let existed = regular(path)?;
    let mut file = if existed {
        OpenOptions::new()
            .append(true)
            .open(path)
            .map_err(|e| error("append", e))?
    } else {
        new_file(path)?
    };
    let current = file
        .metadata()
        .map_err(|e| error("append_metadata", e))?
        .len();
    if current
        .checked_add(bytes.len() as u64)
        .is_none_or(|len| len > limit as u64)
    {
        return Err(error(
            "append",
            "segment exceeds the filesystem store byte limit",
        ));
    }
    file.write_all(bytes).map_err(|e| error("append", e))
}
