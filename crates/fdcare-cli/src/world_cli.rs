//! Operator world discovery and session I/O for the pure §27.5 context kernel.

use super::*;
use fdcare_claim::envelope::ListPage;
use fdcare_cli::verbs::VerbKind;
use fdcare_world::binding::{
    BoundWorld, MAX_WORLD_CATALOG_BYTES, MAX_WORLD_SESSION_BYTES, SessionBinding,
    WorldBindingError, WorldCatalog, WorldDescriptor, WorldOperation, require_bound,
};
use std::io::{self, Read};
use std::sync::atomic::{AtomicU64, Ordering};

fn invalid(detail: impl Into<String>) -> WorldBindingError {
    WorldBindingError::InvalidInput {
        detail: detail.into(),
    }
}

fn read_bounded(path: &Path, max: usize) -> io::Result<String> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a regular file",
        ));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file exceeds size limit",
        ));
    }
    String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "expected UTF-8"))
}

fn read_session(path: &Path) -> Result<Option<SessionBinding>, WorldBindingError> {
    if path.as_os_str().is_empty() {
        return Err(invalid("FDCARE_SESSION requires a file path"));
    }
    match read_bounded(path, MAX_WORLD_SESSION_BYTES) {
        Ok(text) => SessionBinding::from_toml(&text).map(Some),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(invalid(format!("cannot read world session: {error}"))),
    }
}

fn environment_world(env: &CliEnv) -> Option<&str> {
    env.get("FDCARE_WORLD")
        .or_else(|| env.get("FDCARE_WORLD_ID"))
}

/// Resolve the context once at the dispatch boundary. The positional target of 'world open'
/// is explicit and can repair a stale session. No context source grants authority.
pub(super) fn resolve(
    parsed: &mut ParsedArgs,
    row: &VerbRow,
    rest: &[String],
    env: &CliEnv,
    milestone: Milestone,
) -> Result<(), WorldBindingError> {
    if parsed.explicit_worlds.iter().any(|id| is_real_world(id)) {
        return Err(WorldBindingError::RealClosed);
    }
    let target = if row.id == "verb-world-open" {
        let [selected] = rest else {
            return Err(invalid("world open requires one world ID"));
        };
        if is_real_world(selected) {
            return Err(WorldBindingError::RealClosed);
        }
        Some(selected.as_str())
    } else {
        None
    };
    let flag = match parsed.explicit_worlds.as_slice() {
        [] => None,
        [id] => Some(id.as_str()),
        _ => return Err(invalid("supply --world only once")),
    };
    if let (Some(selected), Some(other)) = (target, flag)
        && selected != other
    {
        return Err(WorldBindingError::WorldMismatch {
            detail: "world open target differs from --world".into(),
        });
    }
    let explicit = target.or(flag);
    let environment = environment_world(env);
    if explicit.is_none() && environment.is_some_and(is_real_world) {
        return Err(WorldBindingError::ImplicitReal);
    }
    if let Some(path) = env.get("FDCARE_WORLD_CATALOG") {
        let contents = read_bounded(Path::new(path), MAX_WORLD_CATALOG_BYTES)
            .map_err(|err| invalid(format!("cannot read FDCARE_WORLD_CATALOG: {err}")))?;
        parsed.world_catalog = WorldCatalog::from_toml(&contents).map_err(|err| match err {
            WorldBindingError::InvalidInput { .. } => invalid("invalid world catalog; expected fdcare.world_catalog/1 with unique id and hexadecimal data_hash entries"),
            err => err,
        })?;
    }
    let session = if explicit.is_none() && environment.is_none() && row.id != "verb-world-list" {
        env.get("FDCARE_SESSION")
            .map(|path| read_session(Path::new(path)))
            .transpose()?
            .flatten()
    } else {
        None
    };
    parsed.bound_world =
        parsed
            .world_catalog
            .resolve(explicit, environment, session.as_ref(), milestone)?;
    if let Some(bound) = &parsed.bound_world {
        parsed.world_id = bound.descriptor().selector().to_string();
        let operation = match row.kind {
            VerbKind::Read | VerbKind::Explain => WorldOperation::Read,
            VerbKind::Plan | VerbKind::Prepare | VerbKind::Advise => WorldOperation::Prepare,
            VerbKind::Execute | VerbKind::Commit | VerbKind::Admin | VerbKind::Attest => {
                WorldOperation::Execute
            }
        };
        bound.guard(operation, None)?;
    } else if !matches!(row.cluster.as_str(), "surface" | "scope" | "substrate")
        && !matches!(
            row.id.as_str(),
            "verb-world-list" | "verb-doctor" | "verb-triage" | "verb-next" | "verb-key-show"
        )
    {
        return Err(WorldBindingError::Unbound);
    }
    Ok(())
}

pub(super) fn refused(
    row: &VerbRow,
    regs: &CliRegistries,
    as_of: &str,
    parsed: &ParsedArgs,
    env: &CliEnv,
    error: &WorldBindingError,
) -> CliResult {
    // Discovery skips the saved session, but still checks the inherited world.
    // Reuse the loaded catalog to avoid suggesting a command that would loop
    // on the same rejection. Help runs before binding, even with a bad default.
    let discovery = if matches!(error, WorldBindingError::InvalidInput { .. })
        && parsed.explicit_worlds.len() > 1
    {
        Some(fdcare_cmd("world list", vec!["--help".to_owned()]))
    } else if matches!(error, WorldBindingError::NotAdmitted { .. })
        && let Some(list) = regs.verbs.active_by_id("verb-world-list")
    {
        let available = parsed.world_catalog.resolve(
            None,
            environment_world(env),
            None,
            regs.verbs.active_milestone(),
        );
        let flag = if available.is_ok() {
            "--json"
        } else {
            "--help"
        };
        Some(fdcare_cmd(&list.name, vec![flag.to_owned()]))
    } else {
        None
    };
    let guidance = discovery.as_ref().map(CommandTemplate::render_display);
    let mut result = build_refusal_cli_result(
        &regs.catalog,
        &row.name,
        parsed
            .bound_world
            .as_ref()
            .map(|_| parsed.world_id.as_str()),
        as_of,
        &error.to_refusal(),
        discovery,
        parsed.json_mode,
        None,
    );
    if let Some(command) = guidance {
        result
            .stderr
            .push_str(&format!("For world discovery, run `{command}`.\n"));
    }
    result
}

/// The rename publishes a complete session in a single step, including on concurrent opens.
/// Only replace a session file; a misconfigured session path may point to the catalog itself.
fn persist(path: &Path, bound: &BoundWorld) -> Result<(), WorldBindingError> {
    let session = SessionBinding::from_bound(bound);
    if let Ok(meta) = fs::symlink_metadata(path)
        && !meta.is_file()
    {
        return Err(invalid("session destination must be a regular file"));
    }
    if read_session(path)?.as_ref() == Some(&session) {
        return Ok(());
    }
    static NEXT_FILE: AtomicU64 = AtomicU64::new(0);
    let (temp, mut file) = loop {
        let temp = path.with_file_name(format!(
            ".fdcare-session-{}-{}",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)
        ));
        if temp == path {
            continue;
        }
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        match options.open(&temp) {
            Ok(file) => break (temp, file),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(invalid(format!("cannot create world session: {err}"))),
        }
    };
    let publish = (|| -> io::Result<()> {
        file.write_all(session.to_toml().as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if let Err(error) = publish {
        let _ = fs::remove_file(temp);
        return Err(invalid(format!("cannot publish world session: {error}")));
    }
    Ok(())
}

fn descriptor(entry: &WorldDescriptor) -> JsonObject {
    let mut data = JsonObject::new();
    data.insert("id", JsonValue::Str(entry.selector().to_string()));
    data.insert("data_hash", JsonValue::Str(entry.data_hash().to_hex()));
    data
}

fn list(
    parsed: &ParsedArgs,
    milestone: Milestone,
) -> Result<(JsonValue, ListPage, String), WorldBindingError> {
    let limit = parsed
        .limit
        .as_deref()
        .unwrap_or("50")
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=1_000).contains(n))
        .ok_or_else(|| invalid("--limit must be in 1..=1000"))?;
    let offset = parsed
        .cursor
        .as_deref()
        .unwrap_or("0")
        .parse::<usize>()
        .map_err(|_| invalid("--cursor must be a nonnegative offset"))?;
    let available = parsed.world_catalog.available(milestone);
    if offset > available.len() {
        return Err(invalid("--cursor is beyond the catalog"));
    }
    let mut data = Vec::new();
    let mut bytes = 0;
    let mut text = String::new();
    for entry in available.iter().skip(offset).take(limit as usize) {
        let item = JsonValue::Object(descriptor(entry));
        bytes += item.to_canonical_json().len() + 1;
        // Reserve room for page, context and certificate in the 32 KiB envelope.
        if bytes > 24 * 1024 {
            break;
        }
        text.push_str(&format!("{}  {}\n", entry.selector(), entry.data_hash()));
        data.push(item);
    }
    let end = offset + data.len();
    let more = end < available.len();
    let page = ListPage::new(
        limit,
        parsed.cursor.as_ref().map(|_| offset.to_string()),
        more.then(|| end.to_string()),
        more,
    )
    .expect("validated limit");
    if available.is_empty() {
        text.push_str("No worlds configured. Set FDCARE_WORLD_CATALOG to an operator-provided world catalog.\n");
    } else if more {
        text.push_str(&format!("Continue with --cursor {end}.\n"));
    }
    Ok((JsonValue::Array(data), page, text))
}

pub(super) fn handle_world(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    let result = (|| {
        if row.id != "verb-world-open" && !rest.is_empty() {
            return Err(invalid(format!(
                "{} takes no positional arguments",
                row.name
            )));
        }
        if row.id == "verb-world-list" {
            let (data, page, text) = list(parsed, regs.verbs.active_milestone())?;
            return Ok(("worlds", data, Some(page), text));
        }
        let bound = require_bound(parsed.bound_world.as_ref())?;
        let mut data = descriptor(bound.descriptor());
        data.insert("source", JsonValue::Str(bound.source().as_str().into()));
        let mut text = format!(
            "{}  {}  ({})\n",
            parsed.world_id,
            bound.descriptor().data_hash(),
            bound.source().as_str()
        );
        if row.id == "verb-world-open" {
            if let Some(path) = env.get("FDCARE_SESSION") {
                persist(Path::new(path), bound)?;
                text.push_str("Bound in FDCARE_SESSION.\n");
            } else {
                text.push_str("Bound for this invocation. Use --world on the next command or set FDCARE_SESSION to persist the selection.\n");
            }
            data.insert(
                "session_saved",
                JsonValue::Bool(env.get("FDCARE_SESSION").is_some()),
            );
        }
        Ok(("world_context", JsonValue::Object(data), None, text))
    })();
    let (key, data, page, text) = match result {
        Ok(result) => result,
        Err(error) => return refused(row, regs, as_of, parsed, env, &error),
    };
    let digest = parsed.world_catalog.digest().to_hex();
    let stdout = if parsed.json_mode {
        let envelope = build_ok_envelope(
            &row.name,
            &parsed.world_id,
            as_of,
            "CELL-WORLD-CATALOG",
            &digest,
            key,
            data,
            page,
            Vec::new(),
        );
        format!("{}\n", envelope.to_canonical_json())
    } else {
        text
    };
    CliResult {
        exit_code: 0,
        stdout,
        stderr: String::new(),
        trace_event: format_trace(&row.name, 0, None, None, &parsed.world_id, &digest),
    }
}
