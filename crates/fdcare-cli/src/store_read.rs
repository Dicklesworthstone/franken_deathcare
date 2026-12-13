//! Shared configuration and authenticated access to a provisioned ledger.
use std::io::Read;
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_claim::envelope::format_dc_instant_rfc3339;
use fdcare_core::ids::{TenantId, WorldRef};
use fdcare_core::time::DcInstant;
use fdcare_ledger::ledger::{CellId, CellMacKey, LedgerReader, LedgerRefusal, NoopTraceSink};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};

use super::{
    AnchorFreshness, AnchorHead, BTreeMap, CliEnv, CliRegistries, CliResult, DeterminismClass,
    Digest32, EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonValue, Locator,
    ParsedArgs, Path, RaiseContext, RefusalBasis, RefusalCode, VerbRow, build_refusal_cli_result,
    format_trace, format_unix_utc, fs, parse_toml,
};

#[derive(Debug)]
pub(super) struct ReadError(pub u16, pub String);

impl ReadError {
    pub(super) fn usage(message: &str) -> Self {
        Self(346, message.to_string())
    }
}

pub(super) fn read_store(
    env: &CliEnv,
    world: &WorldRef,
) -> Result<(FilesystemStore, Vec<CellId>), ReadError> {
    open_store(env, world, FilesystemStore::open_read_only)
}

pub(super) fn write_store(
    env: &CliEnv,
    world: &WorldRef,
) -> Result<(FilesystemStore, Vec<CellId>), ReadError> {
    open_store(env, world, FilesystemStore::open_read_write)
}

fn open_store(
    env: &CliEnv,
    world: &WorldRef,
    open: impl FnOnce(
        &Path,
        StoreIdentity,
        BTreeMap<CellId, CellMacKey>,
    ) -> Result<FilesystemStore, fdcare_runtime::filesystem::FilesystemStoreError>,
) -> Result<(FilesystemStore, Vec<CellId>), ReadError> {
    let required = |name| {
        env.get(name)
            .ok_or_else(|| ReadError(346, format!("set {name} to open a provisioned ledger")))
    };
    let tenant = TenantId::mint(required("FDCARE_TENANT")?)
        .map_err(|_| ReadError::usage("invalid FDCARE_TENANT identifier"))?;
    let root = Path::new(required("FDCARE_STORE_ROOT")?);
    let key_file = Path::new(required("FDCARE_STORE_KEYS")?);
    if !key_file.is_absolute() || !root.is_absolute() {
        return Err(ReadError::usage(
            "FDCARE_STORE_ROOT and FDCARE_STORE_KEYS must be absolute paths",
        ));
    }

    // The manifest authenticates the exact set of provisioned cells. Keep raw key
    // bytes and parser diagnostics out of CLI output, including usage refusals.
    let mut config = String::new();
    let unavailable = || ReadError(235, "cannot read the operator cell-key file".to_owned());
    let meta = fs::metadata(key_file).map_err(|_| unavailable())?;
    if !meta.is_file() || meta.len() > 4096 {
        return Err(ReadError::usage(
            "FDCARE_STORE_KEYS must be a regular cell-key file of at most 4096 bytes",
        ));
    }
    fs::File::open(key_file)
        .map_err(|_| unavailable())?
        .take(4097)
        .read_to_string(&mut config)
        .map_err(|_| unavailable())?;
    if config.len() > 4096 {
        return Err(ReadError::usage("cell-key file exceeds 4096 bytes"));
    }
    let invalid = || {
        ReadError::usage(
            "cell-key file requires one unique cell = \"64 hex digits\" entry per provisioned cell",
        )
    };
    let doc = parse_toml(&config).map_err(|_| invalid())?;
    let mut keys = BTreeMap::new();
    for (name, value) in doc.root {
        let cell = CellId::parse(&name).map_err(|_| invalid())?;
        let key = Digest32::from_hex(value.as_str().ok_or_else(invalid)?).map_err(|_| invalid())?;
        if key.as_bytes() == &[0; 32]
            || keys
                .insert(cell, CellMacKey::from_bytes(key.into_bytes()))
                .is_some()
        {
            return Err(invalid());
        }
    }
    if keys.is_empty() {
        return Err(invalid());
    }
    let cells = keys.keys().copied().collect();
    let store = open(root, StoreIdentity::new(world.clone(), tenant), keys)
        .map_err(|e| ReadError(e.code(), e.to_string()))?;
    Ok((store, cells))
}

pub(super) fn clock(env: &CliEnv) -> Result<(DcInstant, String), ReadError> {
    let seconds = if let Some(epoch) = env.get("SOURCE_DATE_EPOCH") {
        epoch
            .parse()
            .map_err(|_| ReadError::usage("invalid SOURCE_DATE_EPOCH"))?
    } else {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|t| i64::try_from(t.as_secs()).ok())
            .ok_or_else(|| ReadError(248, "system UTC clock unavailable".to_owned()))?
    };
    let now = DcInstant::from_secs(seconds)
        .map_err(|_| ReadError::usage("clock is outside supported range"))?;
    Ok((now, format_unix_utc(seconds)))
}

/// Captures and forecast commitments retain microseconds. Rounding the live
/// clock down to a whole second would put recent evidence in the future.
pub(super) fn precise_clock(env: &CliEnv) -> Result<(DcInstant, String), ReadError> {
    if env.get("SOURCE_DATE_EPOCH").is_some() {
        return clock(env);
    }
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_micros()).ok())
        .ok_or_else(|| ReadError(248, "system UTC clock unavailable".into()))?;
    let instant = DcInstant::from_micros(micros);
    Ok((instant, format_dc_instant_rfc3339(instant)))
}

pub(super) fn handle(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    let (result, resource, rule) = match row.id.as_str() {
        "verb-ledger-head" => (
            ledger_head(row, rest, parsed, regs, env),
            "head",
            "INV-LEDGER-6",
        ),
        "verb-forecast-ledger" => (
            super::forecast_read::read(row, rest, parsed, regs, env),
            "CELL-FCST",
            "INV-FCST-2",
        ),
        "verb-forecast-score" => (
            super::forecast_score::read(row, rest, parsed, regs, env),
            "CELL-FCST",
            "INV-FCST-4",
        ),
        "verb-forecast-register" => (
            super::forecast_register::register(row, rest, parsed, regs, env),
            "CELL-FCST",
            "INV-FCST-1",
        ),
        "verb-forecast-resolve" => (
            super::forecast_resolve::resolve(row, rest, parsed, regs, env),
            "CELL-TAPE",
            "INV-P4",
        ),
        "verb-forecast-due" | "verb-forecast-lanes" => (
            super::forecast_queries::read(row, rest, parsed, regs, env),
            "CELL-FCST",
            "INV-FCST-1",
        ),
        _ => (
            super::tape_read::read(row, rest, parsed, regs, env),
            "CELL-TAPE",
            "INV-TAPE-1",
        ),
    };
    match result {
        Ok(result) => result,
        Err(ReadError(code, detail)) => {
            let refusal = regs
                .catalog
                .raise(
                    RefusalCode::new(code).expect("valid ledger read refusal"),
                    RaiseContext::new(
                        detail,
                        Locator::resource("ledger", resource),
                        RefusalBasis::EpistemicRule { rule: rule.into() },
                    ),
                )
                .expect("registered ledger read refusal");
            build_refusal_cli_result(
                &regs.catalog,
                &row.name,
                Some(&parsed.world_id),
                as_of,
                &refusal,
                None,
                parsed.json_mode,
                None,
            )
        }
    }
}

fn ledger_head(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
) -> Result<CliResult, ReadError> {
    if !rest.is_empty() {
        return Err(ReadError::usage("ledger head accepts --cell <cell>"));
    }
    let requested = parsed
        .cell
        .as_deref()
        .map(CellId::parse)
        .transpose()
        .map_err(|e| match e {
            LedgerRefusal::SealedCellForbidden { .. } => ReadError(e.code(), e.to_string()),
            _ => ReadError::usage("unknown ledger cell; consult ledger head for provisioned cells"),
        })?;
    let world = parsed
        .bound_world
        .as_ref()
        .ok_or_else(|| ReadError(345, "ledger head requires a bound world".into()))?
        .world();
    let (_, as_of) = clock(env)?;
    let (mut store, all_cells) = read_store(env, world)?;
    // The store holds shared leases for this entire authenticated snapshot, including empty heads.
    if requested.is_some_and(|cell| !all_cells.contains(&cell)) {
        return Err(ReadError::usage(
            "requested cell has not been provisioned in this partition",
        ));
    }
    let cells = requested
        .as_ref()
        .map_or(all_cells.as_slice(), std::slice::from_ref);
    let reader = LedgerReader::new(world.kind());
    let snapshot = reader
        .snapshot_closed_anchor(&mut store, &all_cells, &mut NoopTraceSink)
        .map_err(|e| ReadError(e.code(), e.to_string()))?;
    let anchor_ref = snapshot
        .to_anchor_ref()
        .map_err(|e| ReadError(e.code(), e.to_string()))?;
    let mut text = format!("Anchor {anchor_ref}\n");
    let mut empty = Vec::new();
    for &cell in cells {
        match snapshot.hwm(cell) {
            Some((seq, digest)) => text.push_str(&format!("{cell}  {seq}  {digest}\n")),
            None => {
                empty.push(JsonValue::Str(cell.canonical_id().to_owned()));
                text.push_str(&format!("{cell}  empty\n"));
            }
        }
    }
    let heads = snapshot
        .0
        .into_iter()
        .map(|(cell, seq, digest)| AnchorHead {
            cell: cell.canonical_id().to_owned(),
            seq,
            digest: digest.to_hex(),
        })
        .collect();
    let envelope = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld {
            kind: world.kind(),
            instance: world.instance().as_str().to_owned(),
            tenant: Some(store.identity().tenant().as_str().to_owned()),
        })
        .anchor(EnvelopeAnchor {
            heads,
            as_of: Some(as_of),
            freshness: AnchorFreshness::Current,
        })
        .data_extension("anchor_ref", JsonValue::Str(anchor_ref.to_string()))
        .data_extension(
            "cells",
            JsonValue::Array(
                cells
                    .iter()
                    .map(|cell| JsonValue::Str(cell.canonical_id().to_owned()))
                    .collect(),
            ),
        )
        .data_extension("empty_cells", JsonValue::Array(empty))
        .seal(DeterminismClass::Exact)
        .build()
        .map_err(|e| ReadError(e.code(), e.to_string()))?;
    Ok(CliResult {
        exit_code: 0,
        stdout: if parsed.json_mode {
            format!("{}\n", envelope.to_canonical_json())
        } else {
            text
        },
        stderr: String::new(),
        trace_event: format_trace(
            &row.name,
            0,
            None,
            None,
            &parsed.world_id,
            regs.catalog.refusals_digest(),
        ),
    })
}
