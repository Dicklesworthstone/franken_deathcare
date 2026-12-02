//! `units cards` and `units dialect show <src>` (plan §8.6–§8.7; the 100, 101 and 104 fixes).

use std::fmt::Write as _;

use fdcare_cli::verbs::fdcare_cmd;
use fdcare_core::units::constants::{ConstantLaw, ConstantRow, pinned_constants_registry};

use super::{
    Ctx, Done, JsonValue, Refuse, Sources, decision, int, no_args, object, ok_envelope, one_arg,
    opt, resolver_lanes, s, seal, strs, unknown,
};

/// The dimensions a dialect row must declare for an untyped column (`DialectRow`, §8.4); a
/// column missing any of them stays UNREGISTERED (100).
const DIALECT_DIMENSIONS: [&str; 4] = ["unit", "kind", "support", "zone"];

fn card(row: &ConstantRow) -> JsonValue {
    let (kind, offset_before, offset_after) = match row.law {
        ConstantLaw::Linear { .. } => ("Linear", None, None),
        ConstantLaw::Affine {
            offset_before,
            offset_after,
            ..
        } => (
            "Affine",
            Some(offset_before.to_string()),
            Some(offset_after.to_string()),
        ),
    };
    object(vec![
        ("id", s(row.id.as_str())),
        ("from_unit", s(row.from_unit.as_str())),
        ("to_unit", s(row.to_unit.as_str())),
        ("law", s(kind)),
        ("factor", s(row.law.factor().to_string())),
        ("offset_before", opt(offset_before)),
        ("offset_after", opt(offset_after)),
        ("exact_formula", s(row.exact_formula.as_str())),
        ("standard_id", s(row.standard_id.as_str())),
        ("source", s(row.source.as_str())),
        ("source_digest", opt(row.source_digest.map(|d| d.to_hex()))),
        ("read_status", s(row.read_status.as_str())),
        ("as_of", s(row.as_of.as_str())),
        (
            "admitted_for_conversion",
            JsonValue::Bool(row.is_admitted_for_conversion()),
        ),
    ])
}

/// `units cards [--card <id>]`: the registered conversion cards. At M0 these are the exact
/// definitional constants of `registries/constants.toml`; no validity-boxed card is registered.
pub(super) fn cards(ctx: &Ctx<'_>) -> Result<Done, Refuse> {
    no_args(ctx.rest, &ctx.row.name)?;
    let registry = pinned_constants_registry().map_err(|e| Refuse::new(e.code(), e.to_string()))?;
    let selected: Vec<&ConstantRow> = match ctx.parsed.read_options.get("--card") {
        Some(raw) => {
            let raw = raw.trim();
            let row = registry.get(raw).ok_or_else(|| {
                let ids: Vec<&str> = registry.rows.iter().map(|r| r.id.as_str()).collect();
                unknown("card", raw, &ids, |near| {
                    fdcare_cmd(&ctx.row.name, vec!["--card".to_owned(), near.to_owned()])
                })
            })?;
            vec![row]
        }
        None => registry.rows.iter().collect(),
    };
    let digest = registry.computed_digest;
    let mut text = String::new();
    for row in &selected {
        let _ = writeln!(
            text,
            "{}  {} -> {}  {}  {}  admitted={}",
            row.id,
            row.from_unit,
            row.to_unit,
            row.exact_formula,
            row.read_status.as_str(),
            row.is_admitted_for_conversion()
        );
    }
    text.push_str("no validity-boxed conversion card is registered at M0\n");
    let json = seal(
        ok_envelope(ctx, digest)
            .data_extension("registry", s("registries/constants.toml"))
            .data_extension("registry_digest", s(digest.to_hex()))
            .data_extension("cards", JsonValue::Array(selected.iter().map(|r| card(r)).collect()))
            .data_extension("count", int(selected.len()))
            .data_extension("validity_boxed_cards", JsonValue::Array(Vec::new()))
            .data_extension(
                "rule",
                s("only a listed card converts; a typed-in factor or a value outside a card's validity box refuses 104 (INV-UNIT-2)"),
            ),
    )?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &ctx.row.name,
            "listed",
            &[
                ("cards", selected.len().to_string()),
                ("registry_digest", digest.to_hex()),
            ],
        ),
    })
}

/// `units dialect show <src>`: the source row, the resolver lanes admitted for it, and its
/// registered dialect rows. None is registered at M0, so every untyped column stays UNREGISTERED.
pub(super) fn dialect_show(ctx: &Ctx<'_>) -> Result<Done, Refuse> {
    let raw = one_arg(ctx.rest, &ctx.row.name, "<src>")?;
    let sources = Sources::pinned()?;
    let row = sources.find(raw, |near| fdcare_cmd(&ctx.row.name, vec![near.to_owned()]))?;
    let lanes = resolver_lanes(&row.id);
    let source = object(vec![
        ("id", s(row.id.as_str())),
        ("name", s(row.name.as_str())),
        ("publisher", s(row.publisher.as_str())),
        ("tier", s(row.tier.as_str())),
        ("disposition", s(row.disposition.as_str())),
        ("access", s(row.access.as_str())),
        ("verification", s(row.verification.as_str())),
    ]);
    let mut text = format!(
        "{}  {} ({})\nresolver lanes: {}\ndialect rows: 0; every untyped column is UNREGISTERED (100)\n",
        row.id,
        row.name,
        row.publisher,
        lanes.len()
    );
    if lanes.is_empty() {
        text.push_str("no §10.4 resolver lane is admitted for this source\n");
    }
    let json = seal(
        ok_envelope(ctx, sources.digest)
            .data_extension("source", source)
            .data_extension("registry_digest", s(sources.digest.to_hex()))
            .data_extension("lanes", JsonValue::Array(lanes.clone()))
            .data_extension("dialect_rows", JsonValue::Array(Vec::new()))
            .data_extension("registered_columns", int(0))
            .data_extension("declared_dimensions", strs(DIALECT_DIMENSIONS))
            .data_extension(
                "rule",
                s("a column whose dialect row leaves unit, kind, support or zone undeclared is UNREGISTERED and refuses 100"),
            ),
    )?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &ctx.row.name,
            "shown",
            &[
                ("source", row.id.clone()),
                ("lanes", lanes.len().to_string()),
                ("registry_digest", sources.digest.to_hex()),
            ],
        ),
    })
}
