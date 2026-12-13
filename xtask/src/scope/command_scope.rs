//! §39.2 M0 obligations. This is an acceptance oracle, never a dispatch
//! table. The CLI, docs, help, completions and MCP still use only verbs.toml.
//! Bare invocation is triage. Components, flags, aliases and builder-only
//! xtask work are not additional canonical fdcare commands.
use fdcare_core::registry::{TomlDocument, TomlValue, canonical_digest, load_meta};
use std::collections::{BTreeMap, BTreeSet};

type Requirement = (&'static str, &'static str, &'static str);
#[rustfmt::skip]
pub(crate) const REQUIRED: &[Requirement] = &[
    ("triage", "BD-056", "read"),
    ("next", "BD-056", "read"),
    ("capabilities", "BD-056", "read"),
    ("doctor", "BD-032", "read"),
    ("robot-docs", "BD-055", "explain"),
    ("why", "BD-055", "explain"),
    ("case board", "BD-058", "read"),
    ("world list", "BD-057", "read"),
    ("world open", "BD-057", "read"),
    ("world show", "BD-057", "read"),
    ("claim show", "BD-058", "read"),
    ("refclass list", "BD-058", "read"),
    ("refclass show", "BD-058", "read"),
    ("units show", "BD-058", "read"),
    ("units cards", "BD-058", "read"),
    ("units map", "BD-058", "read"),
    ("units dialect show", "BD-058", "read"),
    ("money show", "BD-058", "read"),
    ("time show", "BD-058", "read"),
    ("calendar show", "BD-058", "read"),
    ("ledger verify", "BD-058", "read"),
    ("cas get", "BD-058", "read"),
    ("cas verify", "BD-058", "read"),
    ("cert show", "BD-058", "read"),
    ("replay", "BD-058", "read"),
    ("verify", "BD-058", "read"),
    ("claim why", "BD-058", "explain"),
    ("claim trace", "BD-058", "explain"),
    ("claim absence", "BD-058", "explain"),
    ("clock explain", "BD-058", "explain"),
    ("ledger anchor", "BD-058", "admin"),
    ("ledger head", "BD-061", "read"),
    ("forecast due", "BD-061", "read"),
    ("forecast score", "BD-061", "read"),
    ("forecast ledger", "BD-061", "read"),
    ("forecast lanes", "BD-061", "read"),
    ("tape show", "BD-061", "read"),
    ("tape status", "BD-061", "read"),
    ("forecast register", "BD-061", "prepare"),
    ("forecast resolve", "BD-061", "prepare"),
    ("atlas node show", "BD-306", "read"),
    ("atlas search", "BD-306", "read"),
    ("demand show", "BD-306", "read"),
    ("demand lanes", "BD-306", "read"),
    ("demand revisions", "BD-306", "read"),
    ("demand vintage list", "BD-306", "read"),
    ("atlas gaps", "BD-044", "read"),
    ("atlas rules list", "BD-228", "read"),
    ("demand vintage import", "BD-306", "execute"),
    ("case show", "BD-307", "read"),
    ("ops snapshot", "BD-307", "read"),
    ("ops capacity show", "BD-307", "read"),
    ("rules show", "BD-308", "read"),
    ("rules coverage", "BD-308", "read"),
    ("rules evaluate", "BD-308", "read"),
    ("data snapshot", "BD-059", "plan"),
    ("data verify-firewall", "BD-059", "read"),
    ("data status", "BD-059", "read"),
    ("data gaps", "BD-059", "read"),
    ("data reconcile", "BD-059", "read"),
    ("data rights show", "BD-059", "read"),
    ("public reproduce", "BD-059", "read"),
    ("stack show", "BD-060", "read"),
    ("scope status", "BD-060", "read"),
    ("crate contract", "BD-060", "read"),
    ("ask list", "BD-060", "read"),
];

// Already shipped at M0, outside the §39.2 denominator. Explicit exceptions
// cannot be used to satisfy missing requirements or admit a third extra.
const EXTRAS: &[Requirement] = &[
    ("completions", "BD-055", "explain"),
    ("key show", "BD-061", "read"),
];
// §39.3 / BD-074 and §39.4 / BD-264, BD-265.
const LATER: &[Requirement] = &[
    ("support check", "BD-074", "M1"),
    ("data import review", "BD-264", "M2"),
    ("data release plan", "BD-265", "M2"),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Inventory {
    pub active: usize,
    pub extras: usize,
    pub proposed: Vec<(&'static str, &'static str)>,
    pub missing: Vec<(&'static str, &'static str)>,
    pub defects: Vec<String>,
    pub digest_valid: bool,
}

impl Inventory {
    pub fn blockers(&self) -> Vec<String> {
        let mut out = self.defects.clone();
        if !self.digest_valid {
            out.push("registries/verbs.toml canonical digest mismatch".into());
        }
        out.extend(
            self.missing
                .iter()
                .map(|(name, owner)| format!("missing M0 command {name} ({owner})")),
        );
        out.extend(
            self.proposed
                .iter()
                .map(|(name, owner)| format!("proposed M0 command {name} ({owner})")),
        );
        out
    }
}

fn field<'a>(r: &'a TomlValue, key: &str) -> &'a str {
    r.get(key).and_then(TomlValue::as_str).unwrap_or("")
}

fn names<'a>(r: &'a TomlValue, key: &str) -> impl Iterator<Item = &'a str> {
    r.get(key)
        .and_then(TomlValue::as_array)
        .into_iter()
        .flatten()
        .map(|v| v.as_str().unwrap_or(""))
}

pub(crate) fn assess(doc: &TomlDocument) -> Inventory {
    let mut out = Inventory {
        digest_valid: load_meta(doc).is_ok_and(|m| m.digest == Some(canonical_digest(doc))),
        ..Default::default()
    };
    let mut index = BTreeMap::new();
    let mut tokens = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for r in doc
        .get("verb")
        .and_then(TomlValue::as_array)
        .into_iter()
        .flatten()
    {
        let name = field(r, "name");
        let id = field(r, "id");
        if id.is_empty() || !ids.insert(id) {
            out.defects
                .push(format!("missing or duplicate id for {name}"));
        }
        for token in std::iter::once(name).chain(names(r, "aliases")) {
            if token.is_empty()
                || token.split_whitespace().collect::<Vec<_>>().join(" ") != token
                || !tokens.insert(token)
            {
                out.defects.push(format!(
                    "invalid or repeated command or alias '{token}' on {name}"
                ));
            }
        }
        let ms = field(r, "milestone");
        if ms == "M0" && !REQUIRED.iter().chain(EXTRAS).any(|entry| entry.0 == name) {
            out.defects.push(format!("unexpected M0 command {name}"));
        }
        if ms != "M0" && field(r, "status") == "active" {
            out.defects
                .push(format!("future command {name} active at M0"));
        }
        if ms == "M0" {
            for key in ["aliases", "worlds", "grant_flags", "flags"] {
                if !r
                    .get(key)
                    .and_then(TomlValue::as_array)
                    .is_some_and(|values| {
                        values
                            .iter()
                            .all(|v| v.as_str().is_some_and(|s| !s.trim().is_empty()))
                    })
                {
                    out.defects
                        .push(format!("{name} requires an array of strings for {key}"));
                }
            }
            if names(r, "worlds").next().is_none()
                || names(r, "worlds").any(|w| !matches!(w, "sim" | "replay" | "shadow"))
            {
                out.defects
                    .push(format!("{name} needs an admitted world list"));
            }
        }
        index.insert(name, r);
    }
    for &(name, owner, ms) in LATER {
        if !index.get(name).is_some_and(|r| {
            field(r, "milestone") == ms
                && field(r, "bead") == owner
                && field(r, "status") == "proposed"
        }) {
            out.defects.push(format!(
                "{name} belongs to {owner} at {ms} and must remain proposed at M0"
            ));
        }
    }
    for &(name, owner, kind) in REQUIRED.iter().chain(EXTRAS) {
        let extra = EXTRAS.iter().any(|entry| entry.0 == name);
        let Some(&r) = index.get(name) else {
            if extra {
                out.defects
                    .push(format!("missing previously admitted command {name}"));
            } else {
                out.missing.push((name, owner));
            }
            continue;
        };
        if field(r, "milestone") != "M0"
            || field(r, "bead") != owner
            || field(r, "kind") != kind
            || field(r, "id") != format!("verb-{}", name.replace(' ', "-"))
        {
            out.defects.push(format!(
                "{name} requires its canonical M0 id, {owner} and kind {kind}"
            ));
        }
        let aliases: BTreeSet<_> = names(r, "aliases").collect();
        let expected = if name == "why" {
            BTreeSet::from(["explain", "refusal explain"])
        } else {
            BTreeSet::new()
        };
        if aliases != expected {
            out.defects
                .push(format!("unexpected or missing alias for {name}"));
        }
        if matches!(name, "ledger anchor" | "demand vintage import") {
            let class = if name == "ledger anchor" {
                "ac.ledger.admin"
            } else {
                "ac.operator.demand_import"
            };
            let excluded = r.get("mcp").and_then(TomlValue::as_table).is_some_and(|m| {
                m.len() == 1
                    && m.get("excluded")
                        .and_then(TomlValue::as_str)
                        .is_some_and(|s| !s.trim().is_empty())
            });
            if !excluded
                || field(r, "action_class") != class
                || field(r, "status") != "proposed"
                || names(r, "grant_flags").next().is_some()
            {
                out.defects.push(format!(
                    "{name} requires separate operator admission, no MCP tool or agent grant"
                ));
            }
        }
        if name == "atlas search"
            && names(r, "flags").any(|f| matches!(f, "--within-min" | "--lane"))
        {
            out.defects.push("atlas search routing flags are M2".into());
        }
        match field(r, "status") {
            "active" if extra => out.extras += 1,
            "active" => out.active += 1,
            "proposed" if !extra => out.proposed.push((name, owner)),
            _ => out.defects.push(format!("invalid M0 status for {name}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::registry::parse_toml;

    fn live() -> TomlDocument {
        parse_toml(include_str!("../../../registries/verbs.toml")).unwrap()
    }

    fn rows(doc: &mut TomlDocument) -> &mut Vec<TomlValue> {
        let Some(TomlValue::Array(rows)) = doc.root.get_mut("verb") else {
            panic!("missing verb array")
        };
        rows
    }

    fn set(doc: &mut TomlDocument, name: &str, key: &str, value: TomlValue) {
        let Some(TomlValue::Table(row)) = rows(doc).iter_mut().find(|r| field(r, "name") == name)
        else {
            panic!("missing {name}")
        };
        row.insert(key.into(), value);
    }

    fn repinned(mut doc: TomlDocument) -> Inventory {
        let digest = canonical_digest(&doc).to_hex();
        let Some(TomlValue::Table(meta)) = doc.root.get_mut("meta") else {
            panic!("missing registry metadata")
        };
        meta.insert("digest".into(), TomlValue::Str(digest));
        let inventory = assess(&doc);
        assert!(inventory.digest_valid);
        inventory
    }

    #[test]
    fn every_required_name_is_indispensable_even_after_repinning() {
        let current = live();
        let actual = assess(&current);
        assert!(actual.digest_valid);
        assert!(actual.defects.is_empty(), "{actual:?}");
        assert_eq!(REQUIRED.len(), 66);
        assert_eq!(actual.extras, 2);
        assert!(actual.missing.is_empty());
        assert_eq!(actual.active + actual.proposed.len(), REQUIRED.len());
        assert_eq!(actual.blockers().len(), actual.proposed.len());
        for &(name, owner, _) in REQUIRED {
            let mut changed = current.clone();
            rows(&mut changed).retain(|r| field(r, "name") != name);
            let missing = repinned(changed);
            assert_eq!(missing.missing, [(name, owner)]);
            assert_eq!(missing.active + missing.proposed.len(), 65);
            assert!(
                missing
                    .blockers()
                    .contains(&format!("missing M0 command {name} ({owner})"))
            );
            for (key, value) in [("bead", "BD-999"), ("milestone", "M2")] {
                let mut changed = current.clone();
                set(&mut changed, name, key, TomlValue::Str(value.into()));
                assert!(
                    repinned(changed).defects.iter().any(|d| d.contains(name)),
                    "{name} {key}"
                );
            }
        }
    }

    #[test]
    fn aliases_extras_future_rows_and_unsupported_commands_never_earn_credit() {
        let current = live();
        for alias in ["why", "explain", "support check", "extra", "ledger  anchor"] {
            let mut changed = current.clone();
            set(
                &mut changed,
                "triage",
                "aliases",
                TomlValue::Array(vec![TomlValue::Str(alias.into())]),
            );
            let report = repinned(changed);
            assert!(!report.defects.is_empty(), "{alias}");
            assert_eq!(report.active, assess(&current).active);
        }
        for &(name, _, _) in LATER {
            let mut changed = current.clone();
            set(
                &mut changed,
                name,
                "status",
                TomlValue::Str("active".into()),
            );
            assert!(repinned(changed).defects.iter().any(|d| d.contains(name)));
        }
        let mut changed = current.clone();
        set(
            &mut changed,
            "completions",
            "name",
            TomlValue::Str("unsupported".into()),
        );
        assert!(
            repinned(changed)
                .defects
                .iter()
                .any(|d| d.contains("unexpected M0 command unsupported"))
        );
    }

    #[test]
    fn one_admission_removes_one_registry_blocker_without_counting_aliases() {
        let mut changed = live();
        set(
            &mut changed,
            "ask list",
            "status",
            TomlValue::Str("proposed".into()),
        );
        let before = repinned(changed.clone());
        set(
            &mut changed,
            "ask list",
            "status",
            TomlValue::Str("active".into()),
        );
        let after = repinned(changed);
        assert!(after.defects.is_empty());
        assert_eq!(before.active + 1, after.active);
        assert_eq!(before.extras, after.extras);
        assert_eq!(before.blockers().len(), after.blockers().len() + 1);
        assert!(!after.blockers().iter().any(|d| d.contains("ask list")));
    }

    #[test]
    fn operators_cannot_gain_an_agent_grant_projection_or_active_status() {
        let current = live();
        for name in ["ledger anchor", "demand vintage import"] {
            for (key, value) in [
                ("status", TomlValue::Str("active".into())),
                ("grant_flags", TomlValue::Str("--grant".into())),
                ("worlds", TomlValue::Array(Vec::new())),
                ("kind", TomlValue::Str("read".into())),
                ("action_class", TomlValue::Str("ac.ops.read".into())),
                (
                    "grant_flags",
                    TomlValue::Array(vec![TomlValue::Str("--grant".into())]),
                ),
                (
                    "mcp",
                    TomlValue::Table(BTreeMap::from([(
                        "cluster".into(),
                        TomlValue::Str("ops".into()),
                    )])),
                ),
                (
                    "worlds",
                    TomlValue::Array(vec![TomlValue::Str("real".into())]),
                ),
            ] {
                let mut changed = current.clone();
                set(&mut changed, name, key, value);
                assert!(
                    repinned(changed).defects.iter().any(|d| d.contains(name)),
                    "{name} {key}"
                );
            }
        }
    }
}
