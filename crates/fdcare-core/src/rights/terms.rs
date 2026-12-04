//! `FMT-TERMS-1`: the strict-TOML `TermsRow` registry (plan §32.4, App. H.7; `ADR-DATA-08`, R3-S07).
//!
//! One row per source × theme × provider × region × release, carrying its SPDX-style licence id,
//! its [`LicenceObligation`] set, the SHA-256 of the terms text a human read, and the
//! [`HumanRoleKey`] that admitted it. [`TermsDocument`] is both the canonical encoder
//! ([`TermsDocument::to_canonical_toml`]) and the strict decoder ([`TermsDocument::decode_canonical`],
//! [`TermsDocument::decode_with_compat`]), built on the std-only [`parse_toml`]; no dependency is
//! added to this S0 crate.
//!
//! Canonical render (any TOML layout of the same values decodes to the same document):
//!
//! ```toml
//! [meta]
//! schema = "fdcare.terms/1"
//! format = "FMT-TERMS-1"
//!
//! [[terms]]
//! source_id = "4.16"
//! theme = "transportation"
//! release = "2026-11-19.0"
//! licence = "ODbL-1.0"
//! obligations = [{ kind = "Attribution", text = "<blake3 hex>" }, { kind = "ShareAlike", licence = "Odbl10" }]
//! terms_sha256 = "<sha-256 hex>"
//! admitted_by = { human = 7, role = "data-steward", tenant = "T-PROGRAM" }
//! ```
//!
//! `theme`, `provider`, `region` and `release` are omitted when absent; obligations use the same
//! `kind`-tagged objects as the FMT-VINTAGE-1 JSON wire. The decoder refuses unknown and missing
//! keys at every level, wrong value types, empty or control-character strings, non-lowercase or
//! short hex, unknown obligation kinds, obligations that are unsorted or repeated (the set's
//! canonical order is `LicenceObligation`'s `Ord`), rows that are unsorted or repeat a combination
//! key, duplicate TOML keys (the parser refuses them), an unknown header, and the `N−1` header
//! (`fdcare.terms/0`, `FMT-TERMS-0`) unless the caller allows it (`ADR-LEDGER-03`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use super::{LicenceObligation, ShareAlikeLicence};
use crate::acts::{HumanId, HumanRoleKey};
use crate::ids::{Digest32, RoleId, Sha256, TenantId};
use crate::registry::{TomlValue, parse_toml};

/// `[meta].schema` of the frozen version.
pub const FMT_TERMS_1_SCHEMA: &str = "fdcare.terms/1";
/// `[meta].format` of the frozen version.
pub const FMT_TERMS_1_FORMAT: &str = "FMT-TERMS-1";
/// `[meta].schema` of the `N−1` header the compatibility reader accepts.
pub const FMT_TERMS_0_SCHEMA: &str = "fdcare.terms/0";
/// `[meta].format` of the `N−1` header the compatibility reader accepts.
pub const FMT_TERMS_0_FORMAT: &str = "FMT-TERMS-0";

/// The frozen schema signature; its BLAKE3 is the `schema_digest` of the `FMT-TERMS-1` registry row.
pub const FMT_TERMS_1_SCHEMA_SIGNATURE: &str = "FMT-TERMS-1|v1|text-toml-strict|schema=fdcare.terms/1\
|meta=schema,format|terms=source_id,theme?,provider?,region?,release?,licence,obligations,terms_sha256,admitted_by\
|obligation=kind:Attribution(text)/ShareAlike(licence=Odbl10)/Suppression(rule)/NoReidentification\
/NoRedistribution/NoMarketingUse/NoAiTraining/AgreementTerms(agreement)|admitted_by=human,role,tenant\
|order=rows strictly ascending by (source_id,theme,provider,region,release),obligations strictly ascending";

/// Longest accepted text field, in bytes (the same bound as the opaque slug ids).
pub const MAX_TERMS_FIELD_LEN: usize = 256;

/// Largest accepted `admitted_by.human`: a TOML integer is a signed 64-bit value.
const MAX_TOML_HUMAN: u64 = i64::MAX as u64;

const ROOT_KEYS: &[&str] = &["meta", "terms"];
const META_KEYS: &[&str] = &["schema", "format"];
const ROW_KEYS: &[&str] = &[
    "source_id",
    "theme",
    "provider",
    "region",
    "release",
    "licence",
    "obligations",
    "terms_sha256",
    "admitted_by",
];
const ADMITTED_BY_KEYS: &[&str] = &["human", "role", "tenant"];

/// One `FMT-TERMS-1` row (plan §32.4 `TermsRow`): the combination key, the licence it was admitted
/// under, the obligations it binds, the digest of the terms text that was read, and who admitted it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TermsRow {
    pub source_id: String,
    pub theme: Option<String>,
    pub provider: Option<String>,
    pub region: Option<String>,
    pub release: Option<String>,
    pub licence: String,
    pub obligations: BTreeSet<LicenceObligation>,
    pub terms_sha256: Sha256,
    pub admitted_by: HumanRoleKey,
}

/// The combination key a row is registered under, in canonical row order.
type TermsKey<'a> = (
    &'a str,
    Option<&'a str>,
    Option<&'a str>,
    Option<&'a str>,
    Option<&'a str>,
);

impl TermsRow {
    /// The source × theme × provider × region × release key (absent axes sort first).
    fn key(&self) -> TermsKey<'_> {
        (
            self.source_id.as_str(),
            self.theme.as_deref(),
            self.provider.as_deref(),
            self.region.as_deref(),
            self.release.as_deref(),
        )
    }

    fn describe_key(&self) -> String {
        let axis = |v: &Option<String>| v.as_deref().unwrap_or("-").to_owned();
        format!(
            "{}/{}/{}/{}/{}",
            self.source_id,
            axis(&self.theme),
            axis(&self.provider),
            axis(&self.region),
            axis(&self.release)
        )
    }

    /// Check every field the wire constrains beyond its Rust type.
    fn validate(&self, at: &str) -> Result<(), TermsError> {
        check_text(at, "source_id", &self.source_id)?;
        for (key, value) in [
            ("theme", &self.theme),
            ("provider", &self.provider),
            ("region", &self.region),
            ("release", &self.release),
        ] {
            if let Some(v) = value {
                check_text(at, key, v)?;
            }
        }
        check_licence(at, &self.licence)?;
        for ob in &self.obligations {
            if let LicenceObligation::Suppression { rule } = ob {
                check_text(&format!("{at}.obligations"), "rule", rule)?;
            }
        }
        if self.admitted_by.human.as_u64() > MAX_TOML_HUMAN {
            return Err(TermsError::InvalidValue {
                at: format!("{at}.admitted_by"),
                key: "human",
                detail: format!(
                    "{} exceeds the TOML integer range (max {MAX_TOML_HUMAN})",
                    self.admitted_by.human.as_u64()
                ),
            });
        }
        Ok(())
    }
}

/// Which header a decoded document carried.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TermsWireVersion {
    /// The `N−1` header (`fdcare.terms/0`, `FMT-TERMS-0`); accepted only when the caller allows it.
    V0,
    /// The frozen header (`fdcare.terms/1`, `FMT-TERMS-1`).
    V1,
}

/// A validated `FMT-TERMS-1` document: rows in strictly ascending combination-key order.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct TermsDocument {
    rows: Vec<TermsRow>,
}

impl TermsDocument {
    /// Validate `rows` and put them in canonical order; a repeated combination key is refused.
    pub fn new(mut rows: Vec<TermsRow>) -> Result<Self, TermsError> {
        for (i, row) in rows.iter().enumerate() {
            row.validate(&format!("terms[{i}]"))?;
        }
        rows.sort_by(|a, b| a.key().cmp(&b.key()));
        if let Some(i) = (1..rows.len()).find(|&i| rows[i - 1].key() == rows[i].key()) {
            return Err(TermsError::DuplicateRowKey {
                index: i,
                key: rows[i].describe_key(),
            });
        }
        Ok(Self { rows })
    }

    /// The rows, in canonical order.
    #[must_use]
    pub fn rows(&self) -> &[TermsRow] {
        &self.rows
    }

    /// The canonical `FMT-TERMS-1` text of this document.
    #[must_use]
    pub fn to_canonical_toml(&self) -> String {
        render(&self.rows, FMT_TERMS_1_SCHEMA, FMT_TERMS_1_FORMAT)
    }

    /// The same rows under the `N−1` header, solely for N/N−1 compatibility tests and golden vectors.
    #[must_use]
    pub fn to_v0_toml_for_compat_test(&self) -> String {
        render(&self.rows, FMT_TERMS_0_SCHEMA, FMT_TERMS_0_FORMAT)
    }

    /// Decode a `FMT-TERMS-1` document; the `N−1` header is refused.
    pub fn decode_canonical(input: &str) -> Result<Self, TermsError> {
        Self::decode_with_compat(input, false).map(|(doc, _)| doc)
    }

    /// Decode a document, accepting the `N−1` header only when `allow_n_minus_1` is set, and report
    /// which header was read.
    pub fn decode_with_compat(
        input: &str,
        allow_n_minus_1: bool,
    ) -> Result<(Self, TermsWireVersion), TermsError> {
        let doc = parse_toml(input).map_err(|e| TermsError::Toml {
            detail: e.to_string(),
        })?;
        refuse_unknown_keys(&doc.root, "document", ROOT_KEYS)?;
        let meta = req_table(&doc.root, "document", "meta")?;
        refuse_unknown_keys(meta, "meta", META_KEYS)?;
        let schema = req_str(meta, "meta", "schema")?;
        let format = req_str(meta, "meta", "format")?;
        let version = match (schema, format) {
            (FMT_TERMS_1_SCHEMA, FMT_TERMS_1_FORMAT) => TermsWireVersion::V1,
            (FMT_TERMS_0_SCHEMA, FMT_TERMS_0_FORMAT) if allow_n_minus_1 => TermsWireVersion::V0,
            (FMT_TERMS_0_SCHEMA, FMT_TERMS_0_FORMAT) => return Err(TermsError::NMinus1NotAccepted),
            _ => {
                return Err(TermsError::UnsupportedHeader {
                    schema: schema.to_owned(),
                    format: format.to_owned(),
                });
            }
        };
        let raw_rows: &[TomlValue] = match doc.root.get("terms") {
            None => &[],
            Some(v) => v.as_array().ok_or_else(|| TermsError::WrongType {
                at: "document".to_owned(),
                key: "terms",
                expected: "array of tables",
            })?,
        };
        let mut rows = Vec::with_capacity(raw_rows.len());
        for (i, raw) in raw_rows.iter().enumerate() {
            let at = format!("terms[{i}]");
            let row = decode_row(&at, raw)?;
            row.validate(&at)?;
            if let Some(prev) = rows.last().map(TermsRow::key) {
                match prev.cmp(&row.key()) {
                    std::cmp::Ordering::Less => {}
                    std::cmp::Ordering::Equal => {
                        return Err(TermsError::DuplicateRowKey {
                            index: i,
                            key: row.describe_key(),
                        });
                    }
                    std::cmp::Ordering::Greater => {
                        return Err(TermsError::UnsortedRows {
                            index: i,
                            key: row.describe_key(),
                        });
                    }
                }
            }
            rows.push(row);
        }
        Ok((Self { rows }, version))
    }
}

/// Why a `FMT-TERMS-1` document or row was refused.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TermsError {
    /// The strict TOML parser refused the text (syntax, duplicate key, bad escape).
    Toml { detail: String },
    /// `[meta]` names neither the frozen header nor the `N−1` header.
    UnsupportedHeader { schema: String, format: String },
    /// The `N−1` header was read by a caller that does not accept it.
    NMinus1NotAccepted,
    /// A required key is absent.
    MissingKey { at: String, key: &'static str },
    /// A key the format does not define.
    UnknownKey { at: String, key: String },
    /// A key holds the wrong TOML type.
    WrongType {
        at: String,
        key: &'static str,
        expected: &'static str,
    },
    /// A value of the right type that the format does not accept.
    InvalidValue {
        at: String,
        key: &'static str,
        detail: String,
    },
    /// Obligations out of canonical order.
    UnsortedObligations { at: String },
    /// The same obligation twice.
    DuplicateObligation { at: String },
    /// Rows out of canonical combination-key order.
    UnsortedRows { index: usize, key: String },
    /// Two rows for one source × theme × provider × region × release combination.
    DuplicateRowKey { index: usize, key: String },
}

impl fmt::Display for TermsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Toml { detail } => write!(f, "FMT-TERMS-1 TOML refused: {detail}"),
            Self::UnsupportedHeader { schema, format } => write!(
                f,
                "FMT-TERMS-1 unsupported header schema='{schema}' format='{format}' (expected {FMT_TERMS_1_SCHEMA}, {FMT_TERMS_1_FORMAT})"
            ),
            Self::NMinus1NotAccepted => write!(
                f,
                "FMT-TERMS-1 N-1 header ({FMT_TERMS_0_SCHEMA}, {FMT_TERMS_0_FORMAT}) not accepted by this reader"
            ),
            Self::MissingKey { at, key } => write!(f, "FMT-TERMS-1 {at} missing key '{key}'"),
            Self::UnknownKey { at, key } => write!(f, "FMT-TERMS-1 {at} unknown key '{key}'"),
            Self::WrongType { at, key, expected } => {
                write!(f, "FMT-TERMS-1 {at}.{key} must be {expected}")
            }
            Self::InvalidValue { at, key, detail } => {
                write!(f, "FMT-TERMS-1 {at}.{key} invalid: {detail}")
            }
            Self::UnsortedObligations { at } => write!(
                f,
                "FMT-TERMS-1 {at} obligations are not in canonical ascending order"
            ),
            Self::DuplicateObligation { at } => {
                write!(f, "FMT-TERMS-1 {at} repeats an obligation")
            }
            Self::UnsortedRows { index, key } => write!(
                f,
                "FMT-TERMS-1 terms[{index}] ({key}) is out of canonical key order"
            ),
            Self::DuplicateRowKey { index, key } => write!(
                f,
                "FMT-TERMS-1 terms[{index}] repeats the combination key {key}"
            ),
        }
    }
}

impl std::error::Error for TermsError {}

type Table = BTreeMap<String, TomlValue>;

fn refuse_unknown_keys(table: &Table, at: &str, allowed: &[&str]) -> Result<(), TermsError> {
    match table.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(key) => Err(TermsError::UnknownKey {
            at: at.to_owned(),
            key: key.clone(),
        }),
        None => Ok(()),
    }
}

fn req<'a>(table: &'a Table, at: &str, key: &'static str) -> Result<&'a TomlValue, TermsError> {
    table.get(key).ok_or_else(|| TermsError::MissingKey {
        at: at.to_owned(),
        key,
    })
}

fn req_str<'a>(table: &'a Table, at: &str, key: &'static str) -> Result<&'a str, TermsError> {
    req(table, at, key)?
        .as_str()
        .ok_or_else(|| TermsError::WrongType {
            at: at.to_owned(),
            key,
            expected: "a string",
        })
}

fn req_table<'a>(table: &'a Table, at: &str, key: &'static str) -> Result<&'a Table, TermsError> {
    req(table, at, key)?
        .as_table()
        .ok_or_else(|| TermsError::WrongType {
            at: at.to_owned(),
            key,
            expected: "a table",
        })
}

fn opt_str(table: &Table, at: &str, key: &'static str) -> Result<Option<String>, TermsError> {
    match table.get(key) {
        None => Ok(None),
        Some(v) => v
            .as_str()
            .map(|s| Some(s.to_owned()))
            .ok_or_else(|| TermsError::WrongType {
                at: at.to_owned(),
                key,
                expected: "a string",
            }),
    }
}

/// Exactly 64 lowercase hex characters (the one textual form the encoder writes).
fn req_hex32(table: &Table, at: &str, key: &'static str) -> Result<[u8; 32], TermsError> {
    let raw = req_str(table, at, key)?;
    let invalid = |detail: String| TermsError::InvalidValue {
        at: at.to_owned(),
        key,
        detail,
    };
    if raw.len() != 64 || !raw.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(invalid(format!(
            "expected 64 lowercase hex characters, got {raw:?}"
        )));
    }
    Digest32::from_hex(raw)
        .map(Digest32::into_bytes)
        .map_err(|e| invalid(e.to_string()))
}

fn check_text(at: &str, key: &'static str, value: &str) -> Result<(), TermsError> {
    let invalid = |detail: &str| TermsError::InvalidValue {
        at: at.to_owned(),
        key,
        detail: detail.to_owned(),
    };
    if value.is_empty() {
        return Err(invalid("empty string (omit an absent axis instead)"));
    }
    if value.len() > MAX_TERMS_FIELD_LEN {
        return Err(invalid("longer than 256 bytes"));
    }
    if value.chars().any(char::is_control) {
        return Err(invalid("contains a control character"));
    }
    Ok(())
}

/// An SPDX-style licence id: letters, digits, `.`, `-` and `+` (e.g. `ODbL-1.0`, `LicenseRef-x`).
fn check_licence(at: &str, licence: &str) -> Result<(), TermsError> {
    check_text(at, "licence", licence)?;
    if !licence
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
    {
        return Err(TermsError::InvalidValue {
            at: at.to_owned(),
            key: "licence",
            detail: format!("'{licence}' is not an SPDX-style id ([A-Za-z0-9.+-])"),
        });
    }
    Ok(())
}

fn decode_row(at: &str, raw: &TomlValue) -> Result<TermsRow, TermsError> {
    let row = raw.as_table().ok_or_else(|| TermsError::WrongType {
        at: at.to_owned(),
        key: "terms",
        expected: "a table",
    })?;
    refuse_unknown_keys(row, at, ROW_KEYS)?;
    let source_id = req_str(row, at, "source_id")?.to_owned();
    let theme = opt_str(row, at, "theme")?;
    let provider = opt_str(row, at, "provider")?;
    let region = opt_str(row, at, "region")?;
    let release = opt_str(row, at, "release")?;
    let licence = req_str(row, at, "licence")?.to_owned();

    let raw_obligations =
        req(row, at, "obligations")?
            .as_array()
            .ok_or_else(|| TermsError::WrongType {
                at: at.to_owned(),
                key: "obligations",
                expected: "an array of inline tables",
            })?;
    let mut ordered: Vec<LicenceObligation> = Vec::with_capacity(raw_obligations.len());
    for (j, raw_ob) in raw_obligations.iter().enumerate() {
        let ob = decode_obligation(&format!("{at}.obligations[{j}]"), raw_ob)?;
        if let Some(prev) = ordered.last() {
            match prev.cmp(&ob) {
                std::cmp::Ordering::Less => {}
                std::cmp::Ordering::Equal => {
                    return Err(TermsError::DuplicateObligation { at: at.to_owned() });
                }
                std::cmp::Ordering::Greater => {
                    return Err(TermsError::UnsortedObligations { at: at.to_owned() });
                }
            }
        }
        ordered.push(ob);
    }

    let terms_sha256 = Sha256::from_bytes(req_hex32(row, at, "terms_sha256")?);

    let ab_at = format!("{at}.admitted_by");
    let ab = req_table(row, at, "admitted_by")?;
    refuse_unknown_keys(ab, &ab_at, ADMITTED_BY_KEYS)?;
    let human = match req(ab, &ab_at, "human")? {
        TomlValue::Int(n) => u64::try_from(*n)
            .ok()
            .filter(|&h| h <= MAX_TOML_HUMAN)
            .ok_or_else(|| TermsError::InvalidValue {
                at: ab_at.clone(),
                key: "human",
                detail: format!("{n} is outside 0..={MAX_TOML_HUMAN}"),
            })?,
        _ => {
            return Err(TermsError::WrongType {
                at: ab_at,
                key: "human",
                expected: "an integer",
            });
        }
    };
    let role =
        RoleId::mint(req_str(ab, &ab_at, "role")?).map_err(|e| TermsError::InvalidValue {
            at: ab_at.clone(),
            key: "role",
            detail: e.to_string(),
        })?;
    let tenant =
        TenantId::mint(req_str(ab, &ab_at, "tenant")?).map_err(|e| TermsError::InvalidValue {
            at: ab_at.clone(),
            key: "tenant",
            detail: e.to_string(),
        })?;

    Ok(TermsRow {
        source_id,
        theme,
        provider,
        region,
        release,
        licence,
        obligations: ordered.into_iter().collect(),
        terms_sha256,
        admitted_by: HumanRoleKey {
            human: HumanId::mint(human),
            role,
            tenant,
        },
    })
}

fn decode_obligation(at: &str, raw: &TomlValue) -> Result<LicenceObligation, TermsError> {
    let t = raw.as_table().ok_or_else(|| TermsError::WrongType {
        at: at.to_owned(),
        key: "obligations",
        expected: "an inline table",
    })?;
    let kind = req_str(t, at, "kind")?;
    let ob = match kind {
        "Attribution" => {
            refuse_unknown_keys(t, at, &["kind", "text"])?;
            LicenceObligation::Attribution {
                text: Digest32::from_bytes(req_hex32(t, at, "text")?),
            }
        }
        "ShareAlike" => {
            refuse_unknown_keys(t, at, &["kind", "licence"])?;
            let licence = match req_str(t, at, "licence")? {
                "Odbl10" => ShareAlikeLicence::Odbl10,
                other => {
                    return Err(TermsError::InvalidValue {
                        at: at.to_owned(),
                        key: "licence",
                        detail: format!("unknown share-alike licence '{other}'"),
                    });
                }
            };
            LicenceObligation::ShareAlike { licence }
        }
        "Suppression" => {
            refuse_unknown_keys(t, at, &["kind", "rule"])?;
            LicenceObligation::Suppression {
                rule: req_str(t, at, "rule")?.to_owned(),
            }
        }
        "AgreementTerms" => {
            refuse_unknown_keys(t, at, &["kind", "agreement"])?;
            LicenceObligation::AgreementTerms {
                agreement: Digest32::from_bytes(req_hex32(t, at, "agreement")?),
            }
        }
        unit => {
            let ob = match unit {
                "NoReidentification" => LicenceObligation::NoReidentification,
                "NoRedistribution" => LicenceObligation::NoRedistribution,
                "NoMarketingUse" => LicenceObligation::NoMarketingUse,
                "NoAiTraining" => LicenceObligation::NoAiTraining,
                other => {
                    return Err(TermsError::InvalidValue {
                        at: at.to_owned(),
                        key: "kind",
                        detail: format!("unknown obligation kind '{other}'"),
                    });
                }
            };
            refuse_unknown_keys(t, at, &["kind"])?;
            ob
        }
    };
    Ok(ob)
}

/// A TOML basic string literal for `s`.
fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn render_obligation(ob: &LicenceObligation, out: &mut String) {
    match ob {
        LicenceObligation::Attribution { text } => {
            let _ = write!(
                out,
                "{{ kind = \"Attribution\", text = \"{}\" }}",
                text.to_hex()
            );
        }
        LicenceObligation::ShareAlike { licence } => {
            let name = match licence {
                ShareAlikeLicence::Odbl10 => "Odbl10",
            };
            let _ = write!(out, "{{ kind = \"ShareAlike\", licence = \"{name}\" }}");
        }
        LicenceObligation::Suppression { rule } => {
            let _ = write!(out, "{{ kind = \"Suppression\", rule = {} }}", quote(rule));
        }
        LicenceObligation::NoReidentification => {
            out.push_str("{ kind = \"NoReidentification\" }");
        }
        LicenceObligation::NoRedistribution => out.push_str("{ kind = \"NoRedistribution\" }"),
        LicenceObligation::NoMarketingUse => out.push_str("{ kind = \"NoMarketingUse\" }"),
        LicenceObligation::NoAiTraining => out.push_str("{ kind = \"NoAiTraining\" }"),
        LicenceObligation::AgreementTerms { agreement } => {
            let _ = write!(
                out,
                "{{ kind = \"AgreementTerms\", agreement = \"{}\" }}",
                agreement.to_hex()
            );
        }
    }
}

fn render(rows: &[TermsRow], schema: &str, format: &str) -> String {
    let mut out = String::with_capacity(64 + rows.len() * 512);
    let _ = writeln!(
        out,
        "[meta]\nschema = {}\nformat = {}",
        quote(schema),
        quote(format)
    );
    for row in rows {
        out.push_str("\n[[terms]]\n");
        let _ = writeln!(out, "source_id = {}", quote(&row.source_id));
        for (key, value) in [
            ("theme", &row.theme),
            ("provider", &row.provider),
            ("region", &row.region),
            ("release", &row.release),
        ] {
            if let Some(v) = value {
                let _ = writeln!(out, "{key} = {}", quote(v));
            }
        }
        let _ = writeln!(out, "licence = {}", quote(&row.licence));
        out.push_str("obligations = [");
        for (i, ob) in row.obligations.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            render_obligation(ob, &mut out);
        }
        out.push_str("]\n");
        let _ = writeln!(out, "terms_sha256 = \"{}\"", row.terms_sha256.to_hex());
        let _ = writeln!(
            out,
            "admitted_by = {{ human = {}, role = {}, tenant = {} }}",
            row.admitted_by.human.as_u64(),
            quote(row.admitted_by.role.as_str()),
            quote(row.admitted_by.tenant.as_str())
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steward(human: u64) -> HumanRoleKey {
        HumanRoleKey {
            human: HumanId::mint(human),
            role: RoleId::mint("data-steward").expect("role"),
            tenant: TenantId::mint("T-PROGRAM").expect("tenant"),
        }
    }

    fn row(source_id: &str, theme: Option<&str>, release: Option<&str>) -> TermsRow {
        TermsRow {
            source_id: source_id.to_owned(),
            theme: theme.map(str::to_owned),
            provider: None,
            region: None,
            release: release.map(str::to_owned),
            licence: "ODbL-1.0".to_owned(),
            obligations: [
                LicenceObligation::Attribution {
                    text: Digest32::blake3(b"overture attribution"),
                },
                LicenceObligation::ShareAlike {
                    licence: ShareAlikeLicence::Odbl10,
                },
            ]
            .into_iter()
            .collect(),
            terms_sha256: Sha256::digest(b"overture terms page"),
            admitted_by: steward(7),
        }
    }

    fn every_obligation() -> BTreeSet<LicenceObligation> {
        [
            LicenceObligation::Attribution {
                text: Digest32::blake3(b"a"),
            },
            LicenceObligation::ShareAlike {
                licence: ShareAlikeLicence::Odbl10,
            },
            LicenceObligation::Suppression {
                rule: "nchs \"1-9\" \\ rule é".to_owned(),
            },
            LicenceObligation::NoReidentification,
            LicenceObligation::NoRedistribution,
            LicenceObligation::NoMarketingUse,
            LicenceObligation::NoAiTraining,
            LicenceObligation::AgreementTerms {
                agreement: Digest32::blake3(b"dua"),
            },
        ]
        .into_iter()
        .collect()
    }

    fn sample_documents() -> Vec<TermsDocument> {
        let bare = TermsRow {
            source_id: "1.02".to_owned(),
            theme: None,
            provider: None,
            region: None,
            release: None,
            licence: "LicenseRef-cdc-wonder-dua".to_owned(),
            obligations: BTreeSet::new(),
            terms_sha256: Sha256::digest(b"wonder dua"),
            admitted_by: steward(1),
        };
        let mut full = row("4.16", Some("places"), Some("2026-11-19.0"));
        full.provider = Some("Meta \"Places\" \\ é".to_owned());
        full.region = Some("US-TX".to_owned());
        full.obligations = every_obligation();
        full.admitted_by.human = HumanId::mint(MAX_TOML_HUMAN);
        vec![
            TermsDocument::default(),
            TermsDocument::new(vec![bare.clone()]).expect("bare"),
            TermsDocument::new(vec![
                row("4.16", Some("transportation"), Some("2026-11-19.0")),
                row("4.16", Some("addresses"), Some("2026-11-19.0")),
                bare,
                full,
            ])
            .expect("mixed"),
        ]
    }

    #[test]
    fn fmt_terms_1_round_trips_and_renders_one_canonical_text() {
        for doc in sample_documents() {
            let text = doc.to_canonical_toml();
            let back = TermsDocument::decode_canonical(&text).expect("canonical text decodes");
            assert_eq!(back, doc);
            assert_eq!(back.to_canonical_toml(), text);
            let (v1, version) = TermsDocument::decode_with_compat(&text, true).expect("v1");
            assert_eq!((v1, version), (doc.clone(), TermsWireVersion::V1));
        }
        let docs = sample_documents();
        let mixed = &docs[2];
        let keys: Vec<_> = mixed.rows().iter().map(TermsRow::key).collect();
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(
            keys, sorted,
            "TermsDocument::new puts rows in canonical order"
        );
    }

    #[test]
    fn fmt_terms_1_reads_any_layout_of_the_same_values() {
        let docs = sample_documents();
        let doc = &docs[1];
        let text = format!(
            "# hand-written layout\n[meta]\nformat = \"FMT-TERMS-1\"   # order of keys is free\nschema = \"fdcare.terms/1\"\n\n[[terms]]\nadmitted_by = {{ tenant = \"T-PROGRAM\", role = \"data-steward\", human = 1 }}\nterms_sha256 = \"{}\"\nobligations = [\n]\nlicence = \"LicenseRef-cdc-wonder-dua\"\nsource_id = \"1.02\"\n",
            Sha256::digest(b"wonder dua").to_hex()
        );
        let back = TermsDocument::decode_canonical(&text).expect("layout-free decode");
        assert_eq!(&back, doc);
        assert_eq!(back.to_canonical_toml(), doc.to_canonical_toml());
    }

    #[test]
    fn fmt_terms_1_n_minus_1_header_is_read_only_when_allowed() {
        let docs = sample_documents();
        let doc = &docs[2];
        let v0 = doc.to_v0_toml_for_compat_test();
        assert!(v0.contains("schema = \"fdcare.terms/0\"\nformat = \"FMT-TERMS-0\""));
        let (read, version) = TermsDocument::decode_with_compat(&v0, true).expect("N-1 read");
        assert_eq!((&read, version), (doc, TermsWireVersion::V0));
        assert_eq!(
            TermsDocument::decode_canonical(&v0),
            Err(TermsError::NMinus1NotAccepted)
        );
        for (schema, format) in [
            ("fdcare.terms/2", "FMT-TERMS-2"),
            ("fdcare.terms/1", "FMT-TERMS-0"),
            ("fdcare.terms/0", "FMT-TERMS-1"),
        ] {
            let text = doc
                .to_canonical_toml()
                .replacen("fdcare.terms/1", schema, 1)
                .replacen("\"FMT-TERMS-1\"", &format!("\"{format}\""), 1);
            assert_eq!(
                TermsDocument::decode_with_compat(&text, true),
                Err(TermsError::UnsupportedHeader {
                    schema: schema.to_owned(),
                    format: format.to_owned()
                })
            );
        }
    }

    #[test]
    fn fmt_terms_1_refuses_unsorted_and_duplicate_sets() {
        let doc =
            TermsDocument::new(vec![row("4.16", Some("transportation"), Some("r1"))]).expect("doc");
        let text = doc.to_canonical_toml();
        let attribution = format!(
            "{{ kind = \"Attribution\", text = \"{}\" }}",
            Digest32::blake3(b"overture attribution").to_hex()
        );
        let share = "{ kind = \"ShareAlike\", licence = \"Odbl10\" }";
        let canonical_list = format!("[{attribution}, {share}]");
        assert!(text.contains(&canonical_list));

        let swapped = text.replacen(&canonical_list, &format!("[{share}, {attribution}]"), 1);
        assert_eq!(
            TermsDocument::decode_canonical(&swapped),
            Err(TermsError::UnsortedObligations {
                at: "terms[0]".to_owned()
            })
        );
        let repeated = text.replacen(
            &canonical_list,
            &format!("[{attribution}, {attribution}]"),
            1,
        );
        assert_eq!(
            TermsDocument::decode_canonical(&repeated),
            Err(TermsError::DuplicateObligation {
                at: "terms[0]".to_owned()
            })
        );

        let two = TermsDocument::new(vec![
            row("4.16", Some("addresses"), Some("r1")),
            row("4.16", Some("transportation"), Some("r1")),
        ])
        .expect("two rows")
        .to_canonical_toml();
        let (head, rest) = two.split_once("\n[[terms]]").expect("first row");
        let (first, second) = rest.split_once("\n[[terms]]").expect("second row");
        let reversed = format!("{head}\n[[terms]]{second}\n[[terms]]{first}");
        assert!(matches!(
            TermsDocument::decode_canonical(&reversed),
            Err(TermsError::UnsortedRows { index: 1, .. })
        ));
        let doubled = format!("{head}\n[[terms]]{first}\n[[terms]]{first}");
        assert!(matches!(
            TermsDocument::decode_canonical(&doubled),
            Err(TermsError::DuplicateRowKey { index: 1, .. })
        ));
        // The encoder refuses the same combination twice rather than picking one.
        assert!(matches!(
            TermsDocument::new(vec![
                row("4.16", Some("addresses"), Some("r1")),
                row("4.16", Some("addresses"), Some("r1")),
            ]),
            Err(TermsError::DuplicateRowKey { index: 1, .. })
        ));
        // An absent axis and a present one are different keys.
        TermsDocument::new(vec![
            row("4.16", None, Some("r1")),
            row("4.16", Some("a"), Some("r1")),
        ])
        .expect("absent and present theme are distinct combinations");
    }

    #[test]
    fn fmt_terms_1_refuses_unknown_missing_and_mistyped_keys() {
        let docs = sample_documents();
        let text = docs[2].to_canonical_toml();
        let decode = TermsDocument::decode_canonical;

        let unknown_root = format!("{text}\n[extra]\nk = 1\n");
        assert!(
            matches!(decode(&unknown_root), Err(TermsError::UnknownKey { ref key, .. }) if key == "extra")
        );
        let unknown_meta = text.replacen("[meta]\n", "[meta]\nowner = \"x\"\n", 1);
        assert!(
            matches!(decode(&unknown_meta), Err(TermsError::UnknownKey { ref key, .. }) if key == "owner")
        );
        let unknown_row = text.replacen(
            "licence = \"ODbL-1.0\"",
            "licence = \"ODbL-1.0\"\nlicense = \"x\"",
            1,
        );
        assert!(
            matches!(decode(&unknown_row), Err(TermsError::UnknownKey { ref key, .. }) if key == "license")
        );
        let unknown_ob = text.replacen(
            "{ kind = \"NoAiTraining\" }",
            "{ kind = \"NoAiTraining\", text = \"x\" }",
            1,
        );
        assert!(
            matches!(decode(&unknown_ob), Err(TermsError::UnknownKey { ref key, .. }) if key == "text")
        );
        let unknown_ab = text.replacen(
            "tenant = \"T-PROGRAM\" }",
            "tenant = \"T-PROGRAM\", agent = 1 }",
            1,
        );
        assert!(
            matches!(decode(&unknown_ab), Err(TermsError::UnknownKey { ref key, .. }) if key == "agent")
        );

        for key in [
            "source_id",
            "licence",
            "obligations",
            "terms_sha256",
            "admitted_by",
        ] {
            let mut lines: Vec<&str> = text.lines().collect();
            let pos = lines
                .iter()
                .position(|l| l.starts_with(&format!("{key} = ")))
                .expect("key line");
            lines.remove(pos);
            let missing = lines.join("\n");
            assert_eq!(
                decode(&missing),
                Err(TermsError::MissingKey {
                    at: "terms[0]".to_owned(),
                    key
                }),
                "{key}"
            );
        }
        let no_meta = text.replacen(
            "[meta]\nschema = \"fdcare.terms/1\"\nformat = \"FMT-TERMS-1\"\n",
            "",
            1,
        );
        assert!(matches!(
            decode(&no_meta),
            Err(TermsError::MissingKey { key: "meta", .. })
        ));
        let human_str = text.replacen("human = 1,", "human = \"1\",", 1);
        assert!(matches!(
            decode(&human_str),
            Err(TermsError::WrongType { key: "human", .. })
        ));
        let theme_int = text.replacen("theme = \"addresses\"", "theme = 3", 1);
        assert!(matches!(
            decode(&theme_int),
            Err(TermsError::WrongType { key: "theme", .. })
        ));
        let terms_table = "[meta]\nschema = \"fdcare.terms/1\"\nformat = \"FMT-TERMS-1\"\n[terms]\nsource_id = \"1\"\n";
        assert!(matches!(
            decode(terms_table),
            Err(TermsError::WrongType { key: "terms", .. })
        ));
        let dup_key = text.replacen(
            "licence = \"ODbL-1.0\"",
            "licence = \"ODbL-1.0\"\nlicence = \"ODbL-1.0\"",
            1,
        );
        assert!(matches!(decode(&dup_key), Err(TermsError::Toml { .. })));
    }

    #[test]
    fn fmt_terms_1_refuses_bad_values() {
        let docs = sample_documents();
        let text = docs[2].to_canonical_toml();
        let decode = TermsDocument::decode_canonical;
        let sha = Sha256::digest(b"wonder dua").to_hex();

        let upper = text.replacen(&sha, &sha.to_ascii_uppercase(), 1);
        assert!(matches!(
            decode(&upper),
            Err(TermsError::InvalidValue {
                key: "terms_sha256",
                ..
            })
        ));
        let short = text.replacen(&sha, &sha[..62], 1);
        assert!(matches!(
            decode(&short),
            Err(TermsError::InvalidValue {
                key: "terms_sha256",
                ..
            })
        ));
        let bad_kind = text.replacen("kind = \"NoAiTraining\"", "kind = \"NoAITraining\"", 1);
        assert!(matches!(
            decode(&bad_kind),
            Err(TermsError::InvalidValue { key: "kind", .. })
        ));
        let bad_sa = text.replacen("licence = \"Odbl10\"", "licence = \"CcBySa40\"", 1);
        assert!(matches!(
            decode(&bad_sa),
            Err(TermsError::InvalidValue { key: "licence", .. })
        ));
        let empty_theme = text.replacen("theme = \"addresses\"", "theme = \"\"", 1);
        assert!(matches!(
            decode(&empty_theme),
            Err(TermsError::InvalidValue { key: "theme", .. })
        ));
        let ctl = text.replacen("region = \"US-TX\"", "region = \"US\\u0007TX\"", 1);
        assert!(matches!(
            decode(&ctl),
            Err(TermsError::InvalidValue { key: "region", .. })
        ));
        let spaced = text.replacen("licence = \"ODbL-1.0\"", "licence = \"ODbL 1.0\"", 1);
        assert!(matches!(
            decode(&spaced),
            Err(TermsError::InvalidValue { key: "licence", .. })
        ));
        let negative = text.replacen("human = 1,", "human = -1,", 1);
        assert!(matches!(
            decode(&negative),
            Err(TermsError::InvalidValue { key: "human", .. })
        ));
        let too_big = text.replacen(
            &format!("human = {MAX_TOML_HUMAN},"),
            "human = 9223372036854775808,",
            1,
        );
        assert!(matches!(
            decode(&too_big),
            Err(TermsError::InvalidValue { key: "human", .. })
        ));
        let empty_role = text.replacen("role = \"data-steward\"", "role = \"\"", 1);
        assert!(matches!(
            decode(&empty_role),
            Err(TermsError::InvalidValue { key: "role", .. })
        ));

        let mut over = row("4.16", Some("t"), None);
        over.admitted_by.human = HumanId::mint(u64::MAX);
        assert!(matches!(
            TermsDocument::new(vec![over]),
            Err(TermsError::InvalidValue { key: "human", .. })
        ));
        let mut long = row("4.16", Some("t"), None);
        long.release = Some("r".repeat(MAX_TERMS_FIELD_LEN + 1));
        assert!(matches!(
            TermsDocument::new(vec![long]),
            Err(TermsError::InvalidValue { key: "release", .. })
        ));
        let mut empty_rule = row("4.16", Some("t"), None);
        empty_rule
            .obligations
            .insert(LicenceObligation::Suppression {
                rule: String::new(),
            });
        assert!(matches!(
            TermsDocument::new(vec![empty_rule]),
            Err(TermsError::InvalidValue { key: "rule", .. })
        ));
    }
}
