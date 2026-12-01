//! Explicit world discovery and context binding (plan §27.5, `BD-057`).
//!
//! This is a pure context kernel. A catalog entry or session does **not** prove sealer
//! availability, mint a world, identify a principal, grant authority, or admit an effect.
//! The CLI owns file I/O; all parsing, selection, and world guards here are deterministic.
//! There is no default world and no fallback after an invalid higher-priority selector.

use std::collections::BTreeMap;
use std::fmt;

use fdcare_core::ids::{Digest32, WorldInstance, WorldKind, WorldRef};
use fdcare_core::refusal::{
    Locator, RaiseContext, Refusal, RefusalBasis, RefusalCatalog, RefusalCode,
};
use fdcare_core::registry::{Milestone, TomlValue, parse_toml};

/// Operator-provided world-context catalog schema; not an authority registry.
pub const WORLD_CATALOG_SCHEMA: &str = "fdcare.world_catalog/1";
/// Session context schema; never contains credentials or mandates.
pub const WORLD_SESSION_SCHEMA: &str = "fdcare.world_session/1";
/// Bound input sizes before invoking the shared TOML decoder.
pub const MAX_WORLD_CATALOG_BYTES: usize = 1_048_576;
pub const MAX_WORLD_SESSION_BYTES: usize = 4_096;
pub const MAX_WORLD_CATALOG_ENTRIES: usize = 4_096;
/// A selector is an opaque ID, never a path or a shell fragment.
pub const MAX_WORLD_SELECTOR_BYTES: usize = 256;

/// Refusals for world selection, context integrity, and effect routing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldBindingError {
    /// No selector was provided for a domain operation (`345`, exit 2).
    Unbound,
    /// A selected context, session data digest, or effect world disagrees (`308`, exit 7).
    WorldMismatch { detail: String },
    /// Environment and session context may never select Real (`308`, exit 7).
    ImplicitReal,
    /// Real stays closed, including an explicit selector (`325`, exit 7).
    RealClosed,
    /// Replay and Shadow can read/prepare only (`329`, exit 7).
    ReadOnlyWorld { world: String },
    /// Selector, catalog, or session bytes are malformed (`346`, exit 2).
    InvalidInput { detail: String },
    /// A well-formed world is absent from the actual catalog (`346`, exit 2).
    UnknownWorld { world: String },
    /// A world kind has not reached its milestone (`524`, exit 8).
    NotAdmitted { world: String, required: Milestone },
}

impl WorldBindingError {
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::Unbound => 345,
            Self::WorldMismatch { .. } | Self::ImplicitReal => 308,
            Self::RealClosed => 325,
            Self::ReadOnlyWorld { .. } => 329,
            Self::InvalidInput { .. } | Self::UnknownWorld { .. } => 346,
            Self::NotAdmitted { .. } => 524,
        }
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::Unbound | Self::InvalidInput { .. } | Self::UnknownWorld { .. } => 2,
            Self::NotAdmitted { .. } => 8,
            _ => 7,
        }
    }

    /// Use the authoritative refusal registry for family, recovery class, and fix command.
    #[must_use]
    pub fn to_refusal(&self) -> Refusal {
        RefusalCatalog::embedded_m0()
            .raise(
                RefusalCode::new(self.code()).expect("BD-057 refusal is a valid code"),
                RaiseContext::new(
                    self.to_string(),
                    Locator::resource("world", "context"),
                    RefusalBasis::EthicalPolicy,
                ),
            )
            .expect("BD-057 refusal is registered at M0")
    }
}

impl fmt::Display for WorldBindingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unbound => f.write_str("no world bound; run `fdcare world list`"),
            Self::WorldMismatch { detail } => write!(f, "world mismatch: {detail}"),
            Self::ImplicitReal => {
                f.write_str("Real cannot resolve from environment or session context")
            }
            Self::RealClosed => f.write_str("Real stays closed through M4"),
            Self::ReadOnlyWorld { world } => {
                write!(f, "{world} permits reads and preparation only")
            }
            Self::InvalidInput { detail } => f.write_str(detail),
            Self::UnknownWorld { world } => {
                write!(f, "unknown world {world}; run `fdcare world list`")
            }
            Self::NotAdmitted { world, required } => write!(
                f,
                "{world} is not admitted before {}; wait, or draft an amendment",
                required.as_str()
            ),
        }
    }
}

impl std::error::Error for WorldBindingError {}

fn invalid(detail: impl Into<String>) -> WorldBindingError {
    WorldBindingError::InvalidInput {
        detail: detail.into(),
    }
}

/// Canonical `kind:instance` selector, retaining the complete `WorldRef` identity.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WorldSelector(WorldRef);

impl WorldSelector {
    /// Parse §27.5 IDs. There are no legacy aliases, implicit kinds, or default instances.
    /// Sim IDs must name a `W-…` instance; every instance is an ASCII opaque identifier.
    pub fn parse(raw: &str) -> Result<Self, WorldBindingError> {
        if raw.len() > MAX_WORLD_SELECTOR_BYTES {
            return Err(invalid("world selector exceeds 256 bytes"));
        }
        let (kind_text, instance) = raw
            .split_once(':')
            .ok_or_else(|| invalid("world selector must be kind:instance"))?;
        let kind = match kind_text {
            "sim" => WorldKind::Sim,
            "replay" => WorldKind::Replay,
            "shadow" => WorldKind::Shadow,
            "real" => WorldKind::Real,
            _ => return Err(invalid("world kind must be sim, replay, shadow, or real")),
        };
        if instance.is_empty()
            || !instance
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
            || !instance.as_bytes()[0].is_ascii_alphanumeric()
            || instance.ends_with('.')
            || instance.contains("..")
        {
            return Err(invalid(
                "world instance must be an opaque ASCII identifier, not a path or command",
            ));
        }
        if kind == WorldKind::Sim && (!instance.starts_with("W-") || instance.len() == 2) {
            return Err(invalid("Sim world instance must use the W-… namespace"));
        }
        Ok(Self(WorldRef::new(
            kind,
            WorldInstance::mint(instance)
                .map_err(|err| invalid(format!("invalid world instance: {err}")))?,
        )))
    }

    #[must_use]
    pub fn world(&self) -> &WorldRef {
        &self.0
    }

    #[must_use]
    pub const fn kind(&self) -> WorldKind {
        self.0.kind()
    }

    #[must_use]
    pub fn instance(&self) -> &str {
        self.0.instance().as_str()
    }

    /// First milestone for context binding. `None` means permanently closed in this plan.
    #[must_use]
    pub const fn admitted_from(&self) -> Option<Milestone> {
        match self.kind() {
            WorldKind::Sim => Some(Milestone::M0),
            WorldKind::Replay => Some(Milestone::M1),
            WorldKind::Shadow => Some(Milestone::M2),
            WorldKind::Real => None,
        }
    }

    pub fn check_admission(&self, milestone: Milestone) -> Result<(), WorldBindingError> {
        match self.admitted_from() {
            None => Err(WorldBindingError::RealClosed),
            Some(required) if milestone < required => Err(WorldBindingError::NotAdmitted {
                world: self.to_string(),
                required,
            }),
            Some(_) => Ok(()),
        }
    }
}

impl fmt::Display for WorldSelector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self.kind() {
            WorldKind::Sim => "sim",
            WorldKind::Replay => "replay",
            WorldKind::Shadow => "shadow",
            WorldKind::Real => "real",
        };
        write!(f, "{kind}:{}", self.instance())
    }
}

/// Where a context selector came from; none of these sources supplies authority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingSource {
    Explicit,
    Environment,
    Session,
}

impl BindingSource {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Explicit => "explicit",
            Self::Environment => "environment",
            Self::Session => "session",
        }
    }
}

/// Public metadata for a context; it contains no sealed truth, credentials, or authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldDescriptor {
    selector: WorldSelector,
    data_hash: Digest32,
}

impl WorldDescriptor {
    /// Describe an operator-provisioned context, never a Real deployment.
    pub fn new(selector: WorldSelector, data_hash: Digest32) -> Result<Self, WorldBindingError> {
        if selector.kind() == WorldKind::Real {
            return Err(WorldBindingError::RealClosed);
        }
        Ok(Self {
            selector,
            data_hash,
        })
    }

    #[must_use]
    pub fn selector(&self) -> &WorldSelector {
        &self.selector
    }

    #[must_use]
    pub fn data_hash(&self) -> &Digest32 {
        &self.data_hash
    }
}

/// The actual configured contexts. Empty means no worlds are available, not a synthetic default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorldCatalog {
    entries: BTreeMap<WorldSelector, WorldDescriptor>,
}

impl WorldCatalog {
    /// Create a deterministic catalog, refusing repeated identities rather than overwriting them.
    pub fn new(entries: Vec<WorldDescriptor>) -> Result<Self, WorldBindingError> {
        if entries.len() > MAX_WORLD_CATALOG_ENTRIES {
            return Err(invalid("world catalog exceeds 4096 entries"));
        }
        let mut catalog = Self::default();
        for entry in entries {
            let selector = entry.selector.clone();
            if catalog.entries.insert(selector.clone(), entry).is_some() {
                return Err(invalid(format!("duplicate world {selector} in catalog")));
            }
        }
        if catalog.to_toml().len() > MAX_WORLD_CATALOG_BYTES {
            return Err(invalid("canonical world catalog exceeds 1048576 bytes"));
        }
        Ok(catalog)
    }

    /// Read the bounded, strict catalog schema. Unknown fields fail closed so a caller cannot
    /// mistake a supplied scope/mandate for supported authority metadata.
    pub fn from_toml(input: &str) -> Result<Self, WorldBindingError> {
        let doc = parse_bounded(input, MAX_WORLD_CATALOG_BYTES, "world catalog")?;
        check_fields(&doc.root, &["schema", "world"], "world catalog")?;
        check_schema(&doc.root, WORLD_CATALOG_SCHEMA, "world catalog")?;
        let rows = match doc.get("world") {
            None => &[][..],
            Some(TomlValue::Array(rows)) => rows.as_slice(),
            Some(_) => return Err(invalid("world catalog field world must be an array")),
        };
        if rows.len() > MAX_WORLD_CATALOG_ENTRIES {
            return Err(invalid("world catalog exceeds 4096 entries"));
        }
        let mut entries = Vec::with_capacity(rows.len());
        for row in rows {
            let table = row
                .as_table()
                .ok_or_else(|| invalid("world catalog entries must be tables"))?;
            check_fields(table, &["id", "data_hash"], "world entry")?;
            let selector = WorldSelector::parse(string_field(table, "id", "world entry")?)?;
            let data_hash = parse_digest(string_field(table, "data_hash", "world entry")?)?;
            entries.push(WorldDescriptor::new(selector, data_hash)?);
        }
        Self::new(entries)
    }

    /// Deterministic serialization of metadata only, suitable for a persisted operator catalog.
    #[must_use]
    pub fn to_toml(&self) -> String {
        let mut out = format!("schema = \"{WORLD_CATALOG_SCHEMA}\"\n");
        for entry in self.entries.values() {
            out.push_str(&format!(
                "\n[[world]]\nid = \"{}\"\ndata_hash = \"{}\"\n",
                entry.selector, entry.data_hash
            ));
        }
        out
    }

    /// Fingerprint the complete semantic catalog independent of input comments and row order.
    #[must_use]
    pub fn digest(&self) -> Digest32 {
        let mut bytes = b"FDCARE-WORLD-CATALOG-V1\0".to_vec();
        bytes.extend_from_slice(self.to_toml().as_bytes());
        Digest32::blake3(&bytes)
    }

    /// Contexts usable at the active milestone. A future world is never advertised as available.
    #[must_use]
    pub fn available(&self, milestone: Milestone) -> Vec<&WorldDescriptor> {
        self.entries
            .values()
            .filter(|entry| entry.selector.check_admission(milestone).is_ok())
            .collect()
    }

    #[must_use]
    pub fn get(&self, selector: &WorldSelector) -> Option<&WorldDescriptor> {
        self.entries.get(selector)
    }

    /// Bind a listed world, enforcing explicit-vs-implicit Real and milestone admission.
    pub fn bind(
        &self,
        selector: &WorldSelector,
        source: BindingSource,
        milestone: Milestone,
    ) -> Result<BoundWorld, WorldBindingError> {
        if selector.kind() == WorldKind::Real && source != BindingSource::Explicit {
            return Err(WorldBindingError::ImplicitReal);
        }
        selector.check_admission(milestone)?;
        let descriptor = self
            .get(selector)
            .ok_or_else(|| WorldBindingError::UnknownWorld {
                world: selector.to_string(),
            })?;
        Ok(BoundWorld {
            descriptor: descriptor.clone(),
            source,
        })
    }

    /// Resolve `--world` > `FDCARE_WORLD` > the selected `FDCARE_SESSION` contents.
    /// A supplied empty/invalid selector is an error; it never falls through to another source.
    /// Callers should not read the session file at all when an explicit/environment value exists.
    pub fn resolve(
        &self,
        explicit: Option<&str>,
        environment: Option<&str>,
        session: Option<&SessionBinding>,
        milestone: Milestone,
    ) -> Result<Option<BoundWorld>, WorldBindingError> {
        if let Some(raw) = explicit {
            return self
                .bind(
                    &WorldSelector::parse(raw)?,
                    BindingSource::Explicit,
                    milestone,
                )
                .map(Some);
        }
        if let Some(raw) = environment {
            return self
                .bind(
                    &WorldSelector::parse(raw)?,
                    BindingSource::Environment,
                    milestone,
                )
                .map(Some);
        }
        if let Some(session) = session {
            let bound = self.bind(&session.selector, BindingSource::Session, milestone)?;
            if bound.descriptor.data_hash != session.data_hash {
                return Err(WorldBindingError::WorldMismatch {
                    detail: "session data_hash differs from the selected catalog world; reopen the world"
                        .to_owned(),
                });
            }
            return Ok(Some(bound));
        }
        Ok(None)
    }
}

/// Selected context. Its private fields ensure it was resolved against an actual catalog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundWorld {
    descriptor: WorldDescriptor,
    source: BindingSource,
}

impl BoundWorld {
    #[must_use]
    pub fn descriptor(&self) -> &WorldDescriptor {
        &self.descriptor
    }

    #[must_use]
    pub fn world(&self) -> &WorldRef {
        self.descriptor.selector.world()
    }

    #[must_use]
    pub const fn source(&self) -> BindingSource {
        self.source
    }

    /// Guard the full world identity and read/prepare ceiling before routing a domain operation.
    pub fn guard(
        &self,
        operation: WorldOperation,
        expected_world: Option<&WorldRef>,
    ) -> Result<(), WorldBindingError> {
        check_world_operation(self.world(), operation, expected_world)
    }
}

/// Domain operation category, independent of CLI parsing and authority grants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldOperation {
    Read,
    Prepare,
    Execute,
}

/// Guard all world kinds even before catalog admission: Real is closed; world identity must
/// match exactly; Replay and Shadow reject execution. A successful guard grants no authority.
pub fn check_world_operation(
    world: &WorldRef,
    operation: WorldOperation,
    expected_world: Option<&WorldRef>,
) -> Result<(), WorldBindingError> {
    if world.kind() == WorldKind::Real {
        return Err(WorldBindingError::RealClosed);
    }
    if expected_world.is_some_and(|expected| expected != world) {
        return Err(WorldBindingError::WorldMismatch {
            detail: "operation world differs from the selected world kind or instance".to_owned(),
        });
    }
    if operation == WorldOperation::Execute
        && matches!(world.kind(), WorldKind::Replay | WorldKind::Shadow)
    {
        return Err(WorldBindingError::ReadOnlyWorld {
            world: format!("{:?}:{}", world.kind(), world.instance()),
        });
    }
    Ok(())
}

/// Domain verbs call this; orientation verbs can display an unbound context.
pub fn require_bound(bound: Option<&BoundWorld>) -> Result<&BoundWorld, WorldBindingError> {
    bound.ok_or(WorldBindingError::Unbound)
}

/// Persistable context selector. The data fingerprint catches a session pointing at replaced
/// catalog data; it is an integrity check, not a signature or an authority credential.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionBinding {
    selector: WorldSelector,
    data_hash: Digest32,
}

impl SessionBinding {
    #[must_use]
    pub fn from_bound(bound: &BoundWorld) -> Self {
        Self {
            selector: bound.descriptor.selector.clone(),
            data_hash: bound.descriptor.data_hash,
        }
    }

    pub fn from_toml(input: &str) -> Result<Self, WorldBindingError> {
        let doc = parse_bounded(input, MAX_WORLD_SESSION_BYTES, "world session")?;
        check_fields(
            &doc.root,
            &["schema", "world", "data_hash"],
            "world session",
        )?;
        check_schema(&doc.root, WORLD_SESSION_SCHEMA, "world session")?;
        Ok(Self {
            selector: WorldSelector::parse(string_field(&doc.root, "world", "world session")?)?,
            data_hash: parse_digest(string_field(&doc.root, "data_hash", "world session")?)?,
        })
    }

    #[must_use]
    pub fn to_toml(&self) -> String {
        format!(
            "schema = \"{WORLD_SESSION_SCHEMA}\"\nworld = \"{}\"\ndata_hash = \"{}\"\n",
            self.selector, self.data_hash
        )
    }

    #[must_use]
    pub fn selector(&self) -> &WorldSelector {
        &self.selector
    }

    #[must_use]
    pub fn data_hash(&self) -> &Digest32 {
        &self.data_hash
    }
}

fn parse_bounded(
    input: &str,
    limit: usize,
    context: &str,
) -> Result<fdcare_core::registry::TomlDocument, WorldBindingError> {
    if input.len() > limit {
        return Err(invalid(format!("{context} exceeds {limit} bytes")));
    }
    parse_toml(input).map_err(|err| invalid(format!("invalid {context}: {err}")))
}

fn check_fields(
    table: &BTreeMap<String, TomlValue>,
    allowed: &[&str],
    context: &str,
) -> Result<(), WorldBindingError> {
    if let Some(key) = table.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(invalid(format!("unknown {context} field {key}")));
    }
    Ok(())
}

fn string_field<'a>(
    table: &'a BTreeMap<String, TomlValue>,
    key: &str,
    context: &str,
) -> Result<&'a str, WorldBindingError> {
    table
        .get(key)
        .and_then(TomlValue::as_str)
        .ok_or_else(|| invalid(format!("{context} requires string field {key}")))
}

fn check_schema(
    table: &BTreeMap<String, TomlValue>,
    schema: &str,
    context: &str,
) -> Result<(), WorldBindingError> {
    if string_field(table, "schema", context)? != schema {
        return Err(invalid(format!("unsupported {context} schema")));
    }
    Ok(())
}

fn parse_digest(raw: &str) -> Result<Digest32, WorldBindingError> {
    if raw.len() != 64 || !raw.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(invalid(
            "data_hash must be a 64-character hexadecimal digest",
        ));
    }
    Digest32::from_hex(raw).map_err(|err| invalid(format!("invalid data_hash: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> WorldCatalog {
        WorldCatalog::new(
            ["sim:W-a", "sim:W-b", "replay:anchor-a", "shadow:tenant-a"]
                .into_iter()
                .map(|id| {
                    WorldDescriptor::new(
                        WorldSelector::parse(id).expect("selector"),
                        Digest32::blake3(id.as_bytes()),
                    )
                    .expect("descriptor")
                })
                .collect(),
        )
        .expect("catalog")
    }

    fn bound(id: &str, milestone: Milestone) -> BoundWorld {
        catalog()
            .resolve(Some(id), None, None, milestone)
            .expect("resolve")
            .expect("bound")
    }

    #[test]
    fn selector_round_trip_retains_kind_and_instance() {
        for raw in [
            "sim:W-a",
            "replay:anchor-a",
            "shadow:tenant-a",
            "real:tenant-a",
        ] {
            let parsed = WorldSelector::parse(raw).expect("selector");
            assert_eq!(parsed.to_string(), raw);
            assert_eq!(parsed.world().instance().as_str(), parsed.instance());
        }
        assert_eq!(
            WorldSelector::parse("sim:W-a").unwrap().kind(),
            WorldKind::Sim
        );
        assert_ne!(
            WorldSelector::parse("replay:tenant-a").unwrap().world(),
            WorldSelector::parse("shadow:tenant-a").unwrap().world()
        );
    }

    #[test]
    fn selector_rejects_implicit_legacy_ambiguous_and_path_inputs() {
        for raw in [
            "",
            "sim",
            "sim-001",
            "sim:",
            "sim:W-",
            "sim:a",
            "Sim:W-a",
            "sim: W-a",
            "sim:W-a ",
            "sim:W-a\n",
            "sim:W-a:b",
            "sim:W-../x",
            "shadow:..",
            "shadow:../x",
            "shadow:/tenant",
            "shadow:tenant;sh",
            "shadow:tenant$HOME",
            "shadow:é",
            "replay:.a",
        ] {
            assert_eq!(
                WorldSelector::parse(raw).unwrap_err().code(),
                346,
                "{raw:?}"
            );
        }
        assert_eq!(
            WorldSelector::parse(&format!("sim:W-{}", "a".repeat(MAX_WORLD_SELECTOR_BYTES)))
                .unwrap_err()
                .code(),
            346
        );
    }

    #[test]
    fn no_default_world_and_unknown_context_do_not_fabricate_worlds() {
        let empty = WorldCatalog::default();
        assert!(empty.available(Milestone::M0).is_empty());
        assert_eq!(
            empty.resolve(None, None, None, Milestone::M0).unwrap(),
            None
        );
        assert_eq!(require_bound(None).unwrap_err().code(), 345);
        assert_eq!(
            empty
                .resolve(Some("sim:W-a"), None, None, Milestone::M0)
                .unwrap_err()
                .code(),
            346
        );
    }

    #[test]
    fn explicit_then_environment_then_session_without_invalid_fallback() {
        let cat = catalog();
        let session = SessionBinding::from_bound(&bound("sim:W-a", Milestone::M0));
        let explicit = cat
            .resolve(
                Some("sim:W-b"),
                Some("real:tenant-a"),
                Some(&session),
                Milestone::M0,
            )
            .unwrap()
            .unwrap();
        assert_eq!(explicit.descriptor().selector().to_string(), "sim:W-b");
        assert_eq!(explicit.source(), BindingSource::Explicit);
        let env = cat
            .resolve(None, Some("sim:W-b"), Some(&session), Milestone::M0)
            .unwrap()
            .unwrap();
        assert_eq!(env.descriptor().selector().to_string(), "sim:W-b");
        assert_eq!(env.source().as_str(), "environment");
        let selected = cat
            .resolve(None, None, Some(&session), Milestone::M0)
            .unwrap()
            .unwrap();
        assert_eq!(selected.source().as_str(), "session");
        assert_eq!(selected.world(), session.selector().world());
        assert_eq!(
            cat.resolve(Some(""), Some("sim:W-a"), Some(&session), Milestone::M0)
                .unwrap_err()
                .code(),
            346
        );
        assert_eq!(
            cat.resolve(None, Some("unknown"), Some(&session), Milestone::M0)
                .unwrap_err()
                .code(),
            346
        );
        assert_eq!(require_bound(Some(&explicit)).unwrap(), &explicit);
    }

    #[test]
    fn implicit_real_and_explicit_real_refuse_before_catalog_lookup() {
        let cat = catalog();
        assert_eq!(
            cat.resolve(Some("real:tenant-a"), None, None, Milestone::M4)
                .unwrap_err()
                .code(),
            325
        );
        assert_eq!(
            cat.resolve(None, Some("real:tenant-a"), None, Milestone::M4)
                .unwrap_err()
                .code(),
            308
        );
        let session = SessionBinding::from_toml(&format!(
            "schema = \"{WORLD_SESSION_SCHEMA}\"\nworld = \"real:tenant-a\"\ndata_hash = \"{}\"\n",
            Digest32::blake3(b"real")
        ))
        .unwrap();
        assert_eq!(
            cat.resolve(None, None, Some(&session), Milestone::M4)
                .unwrap_err()
                .code(),
            308
        );
        assert_eq!(
            WorldDescriptor::new(
                WorldSelector::parse("real:tenant-a").unwrap(),
                Digest32::blake3(b"real")
            )
            .unwrap_err()
            .code(),
            325
        );
    }

    #[test]
    fn admission_preserves_m0_sim_m1_replay_m2_shadow_ceiling() {
        let cat = catalog();
        assert_eq!(cat.available(Milestone::M0).len(), 2);
        assert_eq!(cat.available(Milestone::M1).len(), 3);
        assert_eq!(cat.available(Milestone::M2).len(), 4);
        assert_eq!(
            cat.resolve(Some("replay:anchor-a"), None, None, Milestone::M0)
                .unwrap_err()
                .code(),
            524
        );
        assert_eq!(
            cat.resolve(Some("shadow:tenant-a"), None, None, Milestone::M1)
                .unwrap_err()
                .code(),
            524
        );
        assert!(
            cat.resolve(Some("shadow:tenant-a"), None, None, Milestone::M2)
                .is_ok()
        );
    }

    #[test]
    fn guards_compare_complete_world_identity_and_refuse_read_only_execution() {
        for (id, milestone) in [
            ("sim:W-a", Milestone::M0),
            ("replay:anchor-a", Milestone::M1),
            ("shadow:tenant-a", Milestone::M2),
        ] {
            let world = bound(id, milestone);
            for operation in [WorldOperation::Read, WorldOperation::Prepare] {
                assert!(world.guard(operation, Some(world.world())).is_ok());
            }
            let other = WorldRef::new(world.world().kind(), WorldInstance::mint("other").unwrap());
            assert_eq!(
                world
                    .guard(WorldOperation::Read, Some(&other))
                    .unwrap_err()
                    .code(),
                308
            );
            let different_kind = WorldRef::new(WorldKind::Replay, world.world().instance().clone());
            if different_kind != *world.world() {
                assert_eq!(
                    world
                        .guard(WorldOperation::Read, Some(&different_kind))
                        .unwrap_err()
                        .code(),
                    308
                );
            }
            match world.world().kind() {
                WorldKind::Sim => assert!(world.guard(WorldOperation::Execute, None).is_ok()),
                _ => assert_eq!(
                    world
                        .guard(WorldOperation::Execute, None)
                        .unwrap_err()
                        .code(),
                    329
                ),
            }
        }
        let real = WorldSelector::parse("real:tenant-a").unwrap();
        for operation in [
            WorldOperation::Read,
            WorldOperation::Prepare,
            WorldOperation::Execute,
        ] {
            assert_eq!(
                check_world_operation(real.world(), operation, None)
                    .unwrap_err()
                    .code(),
                325
            );
        }
    }

    #[test]
    fn catalog_canonical_round_trip_reordering_and_duplicate_guards() {
        let cat = catalog();
        let encoded = cat.to_toml();
        assert_eq!(WorldCatalog::from_toml(&encoded).unwrap(), cat);
        assert_eq!(
            WorldCatalog::from_toml(&format!("# comment\n{encoded}"))
                .unwrap()
                .digest(),
            cat.digest()
        );
        let mut rows = cat.entries.values().cloned().collect::<Vec<_>>();
        rows.reverse();
        assert_eq!(WorldCatalog::new(rows).unwrap().digest(), cat.digest());
        let row = cat.entries.values().next().unwrap().clone();
        assert_eq!(
            WorldCatalog::new(vec![row.clone(), row])
                .unwrap_err()
                .code(),
            346
        );
        assert_eq!(
            WorldCatalog::from_toml(&WorldCatalog::default().to_toml()).unwrap(),
            WorldCatalog::default()
        );
    }

    #[test]
    fn session_round_trip_detects_replaced_world_data_but_not_unrelated_catalog_changes() {
        let bound = bound("sim:W-a", Milestone::M0);
        let session = SessionBinding::from_bound(&bound);
        let decoded = SessionBinding::from_toml(&session.to_toml()).unwrap();
        assert_eq!(decoded, session);
        assert_eq!(decoded.data_hash(), bound.descriptor().data_hash());
        let only_selected = WorldCatalog::new(vec![bound.descriptor().clone()]).unwrap();
        assert!(
            only_selected
                .resolve(None, None, Some(&decoded), Milestone::M0)
                .is_ok()
        );
        let altered = WorldCatalog::new(vec![
            WorldDescriptor::new(
                bound.descriptor().selector().clone(),
                Digest32::blake3(b"replaced"),
            )
            .unwrap(),
        ])
        .unwrap();
        assert_eq!(
            altered
                .resolve(None, None, Some(&decoded), Milestone::M0)
                .unwrap_err()
                .code(),
            308
        );
    }

    #[test]
    fn decoders_reject_unknown_authority_fields_missing_fields_types_and_versions() {
        let session = SessionBinding::from_bound(&bound("sim:W-a", Milestone::M0)).to_toml();
        for malformed in [
            session.replace("fdcare.world_session/1", "fdcare.world_session/2"),
            session.replace("world =", "scope ="),
            session.replace("world = \"sim:W-a\"", "world = 1"),
            format!("{session}mandate = \"admin\"\n"),
            format!("{session}world = \"sim:W-b\"\n"),
            session.replace(&Digest32::blake3(b"sim:W-a").to_hex(), "bad"),
        ] {
            assert_eq!(
                SessionBinding::from_toml(&malformed).unwrap_err().code(),
                346
            );
        }
        for malformed in [
            "".to_owned(),
            "schema = \"fdcare.world_catalog/2\"".to_owned(),
            "schema = \"fdcare.world_catalog/1\"\nworld = 42".to_owned(),
            "schema = \"fdcare.world_catalog/1\"\nworld = [42]".to_owned(),
            "schema = \"fdcare.world_catalog/1\"\n[[world]]\nid = \"sim:W-a\"".to_owned(),
            format!("{}\nscope = \"all\"", catalog().to_toml()),
        ] {
            assert_eq!(WorldCatalog::from_toml(&malformed).unwrap_err().code(), 346);
        }
        assert_eq!(
            SessionBinding::from_toml(&"x".repeat(MAX_WORLD_SESSION_BYTES + 1))
                .unwrap_err()
                .code(),
            346
        );
        assert_eq!(
            WorldCatalog::from_toml(&"x".repeat(MAX_WORLD_CATALOG_BYTES + 1))
                .unwrap_err()
                .code(),
            346
        );
        let row = bound("sim:W-a", Milestone::M0).descriptor().clone();
        assert_eq!(
            WorldCatalog::new(vec![row; MAX_WORLD_CATALOG_ENTRIES + 1])
                .unwrap_err()
                .code(),
            346
        );
    }

    #[test]
    fn binding_refusals_have_registry_exit_codes_and_recovery() {
        let refusals = [
            WorldBindingError::Unbound,
            WorldBindingError::WorldMismatch {
                detail: "different world".to_owned(),
            },
            WorldBindingError::ImplicitReal,
            WorldBindingError::RealClosed,
            WorldBindingError::ReadOnlyWorld {
                world: "replay:anchor".to_owned(),
            },
            invalid("bad selector"),
            WorldBindingError::UnknownWorld {
                world: "sim:W-missing".to_owned(),
            },
            WorldBindingError::NotAdmitted {
                world: "replay:anchor".to_owned(),
                required: Milestone::M1,
            },
        ];
        for error in refusals {
            let refusal = error.to_refusal();
            assert_eq!(refusal.code().as_u16(), error.code());
            assert_eq!(refusal.exit().as_u8(), error.exit_code());
            assert!(!error.to_string().is_empty());
        }
    }
}
