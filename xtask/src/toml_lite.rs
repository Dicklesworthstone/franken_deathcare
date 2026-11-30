//! Minimal, deterministic, std-only TOML parser for `xtask` workspace checks (BD-002).
//!
//! Supports tables (`[a.b]`), array-of-tables (`[[a]]`), dotted keys (`crates.main = [...]`),
//! quoted/literal keys and strings, multiline arrays, inline tables (`{ k = v }`), booleans,
//! signed integers, and `#` comments. Zero external dependencies, `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

/// Parsed TOML value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Str(String),
    Int(i64),
    Bool(bool),
    Array(Vec<Value>),
    Table(BTreeMap<String, Value>),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Self::Array(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    pub fn as_table(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Self::Table(map) => Some(map),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_table().and_then(|t| t.get(key))
    }

    pub fn get_path(&self, path: &[&str]) -> Option<&Value> {
        let mut cur = self;
        for segment in path {
            cur = cur.get(segment)?;
        }
        Some(cur)
    }
}

/// A parsed TOML document represented as its root table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub root: BTreeMap<String, Value>,
}

impl Document {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.root.get(key)
    }

    pub fn get_path(&self, path: &[&str]) -> Option<&Value> {
        let (first, rest) = path.split_first()?;
        let mut cur = self.root.get(*first)?;
        for segment in rest {
            cur = cur.get(segment)?;
        }
        Some(cur)
    }
}

/// Syntax or structural error while parsing TOML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "TOML parse error at line {}: {}",
            self.line, self.message
        )
    }
}

impl std::error::Error for ParseError {}

/// Parse a TOML string into a [`Document`].
pub fn parse(input: &str) -> Result<Document, ParseError> {
    let mut parser = Parser::new(input);
    parser.parse_document()
}

struct Parser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            src: input,
            bytes: input.as_bytes(),
            pos: 0,
            line: 1,
        }
    }

    fn err<T>(&self, message: impl Into<String>) -> Result<T, ParseError> {
        Err(ParseError {
            line: self.line,
            message: message.into(),
        })
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<u8> {
        self.bytes.get(self.pos + 1).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = self.bytes.get(self.pos).copied()?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
        }
        Some(b)
    }

    fn skip_inline_ws(&mut self) {
        while let Some(b) = self.peek() {
            if b == b' ' || b == b'\t' || b == b'\r' {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            while let Some(b) = self.peek() {
                if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
                    self.bump();
                } else {
                    break;
                }
            }
            if self.peek() == Some(b'#') {
                while let Some(b) = self.bump() {
                    if b == b'\n' {
                        break;
                    }
                }
                continue;
            }
            break;
        }
    }

    fn expect_line_end(&mut self) -> Result<(), ParseError> {
        self.skip_inline_ws();
        match self.peek() {
            None => Ok(()),
            Some(b'\n') => {
                self.bump();
                Ok(())
            }
            Some(b'#') => {
                while let Some(b) = self.bump() {
                    if b == b'\n' {
                        break;
                    }
                }
                Ok(())
            }
            Some(other) => self.err(format!("unexpected trailing character '{}'", other as char)),
        }
    }

    fn parse_document(&mut self) -> Result<Document, ParseError> {
        let mut root = BTreeMap::new();
        let mut active_table: Vec<String> = Vec::new();

        loop {
            self.skip_ws_and_comments();
            let Some(b) = self.peek() else {
                break;
            };
            if b == b'[' {
                if self.peek_next() == Some(b'[') {
                    self.bump();
                    self.bump();
                    let path = self.parse_key_path()?;
                    self.skip_inline_ws();
                    if self.bump() != Some(b']') || self.bump() != Some(b']') {
                        return self.err("expected ']]' to close array-of-tables header");
                    }
                    self.expect_line_end()?;
                    push_array_table(&mut root, &path, self.line)?;
                    active_table = path;
                } else {
                    self.bump();
                    let path = self.parse_key_path()?;
                    self.skip_inline_ws();
                    if self.bump() != Some(b']') {
                        return self.err("expected ']' to close table header");
                    }
                    self.expect_line_end()?;
                    ensure_table(&mut root, &path, self.line)?;
                    active_table = path;
                }
            } else {
                let key_path = self.parse_key_path()?;
                self.skip_inline_ws();
                if self.bump() != Some(b'=') {
                    return self.err("expected '=' after key");
                }
                self.skip_inline_ws();
                let val = self.parse_value()?;
                self.expect_line_end()?;

                let target = resolve_active_table_mut(&mut root, &active_table, self.line)?;
                insert_dotted_key(target, &key_path, val, self.line)?;
            }
        }

        Ok(Document { root })
    }

    fn parse_key_path(&mut self) -> Result<Vec<String>, ParseError> {
        let mut segments = Vec::new();
        loop {
            self.skip_inline_ws();
            segments.push(self.parse_key_segment()?);
            self.skip_inline_ws();
            if self.peek() == Some(b'.') {
                self.bump();
            } else {
                break;
            }
        }
        if segments.is_empty() {
            return self.err("empty key path");
        }
        Ok(segments)
    }

    fn parse_key_segment(&mut self) -> Result<String, ParseError> {
        match self.peek() {
            Some(b'"') => self.parse_basic_string(),
            Some(b'\'') => self.parse_literal_string(),
            Some(_) => {
                let start = self.pos;
                while let Some(b) = self.peek() {
                    if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' {
                        self.bump();
                    } else {
                        break;
                    }
                }
                if self.pos == start {
                    return self.err("expected bare or quoted key");
                }
                std::str::from_utf8(&self.bytes[start..self.pos])
                    .map(str::to_owned)
                    .map_err(|_| ParseError {
                        line: self.line,
                        message: "invalid UTF-8 in bare key".to_owned(),
                    })
            }
            None => self.err("unexpected end of input while parsing key"),
        }
    }

    fn parse_value(&mut self) -> Result<Value, ParseError> {
        self.skip_inline_ws();
        match self.peek() {
            Some(b'"') => self.parse_basic_string().map(Value::Str),
            Some(b'\'') => self.parse_literal_string().map(Value::Str),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_inline_table(),
            Some(b't') | Some(b'f') => self.parse_bool(),
            Some(b) if b.is_ascii_digit() || b == b'+' || b == b'-' => self.parse_int(),
            Some(other) => self.err(format!(
                "unsupported value starting with '{}'",
                other as char
            )),
            None => self.err("unexpected end of input while parsing value"),
        }
    }

    fn parse_basic_string(&mut self) -> Result<String, ParseError> {
        if self.bump() != Some(b'"') {
            return self.err("expected '\"'");
        }
        // Multiline basic string """..."""
        if self.peek() == Some(b'"') && self.peek_next() == Some(b'"') {
            self.bump();
            self.bump();
            if self.peek() == Some(b'\r') {
                self.bump();
            }
            if self.peek() == Some(b'\n') {
                self.bump();
            }
            let mut out = String::new();
            while self.pos < self.bytes.len() {
                if self.peek() == Some(b'"')
                    && self.peek_next() == Some(b'"')
                    && self.bytes.get(self.pos + 2) == Some(&b'"')
                {
                    self.bump();
                    self.bump();
                    self.bump();
                    return Ok(out);
                }
                self.read_basic_char(&mut out)?;
            }
            return self.err("unterminated multiline basic string");
        }

        let mut out = String::new();
        while let Some(b) = self.peek() {
            if b == b'"' {
                self.bump();
                return Ok(out);
            }
            if b == b'\n' {
                return self.err("unterminated basic string before newline");
            }
            self.read_basic_char(&mut out)?;
        }
        self.err("unterminated basic string")
    }

    fn read_basic_char(&mut self, out: &mut String) -> Result<(), ParseError> {
        let Some(b) = self.bump() else {
            return self.err("unexpected EOF in string");
        };
        if b == b'\\' {
            let Some(esc) = self.bump() else {
                return self.err("unexpected EOF in string escape");
            };
            match esc {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'b' => out.push('\u{0008}'),
                b'f' => out.push('\u{000C}'),
                other => {
                    return self.err(format!("unsupported escape sequence '\\{}'", other as char));
                }
            }
            return Ok(());
        }
        if b < 0x80 {
            out.push(b as char);
            return Ok(());
        }
        // Decode full UTF-8 scalar in O(1) from `&self.src[start..]`.
        let start = self.pos - 1;
        let Some(ch) = self.src.get(start..).and_then(|s| s.chars().next()) else {
            return self.err("invalid UTF-8 in basic string");
        };
        let extra = ch.len_utf8().saturating_sub(1);
        for _ in 0..extra {
            self.bump();
        }
        out.push(ch);
        Ok(())
    }

    fn parse_literal_string(&mut self) -> Result<String, ParseError> {
        if self.bump() != Some(b'\'') {
            return self.err("expected '\\''");
        }
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b == b'\'' {
                let s = std::str::from_utf8(&self.bytes[start..self.pos])
                    .map(str::to_owned)
                    .map_err(|_| ParseError {
                        line: self.line,
                        message: "invalid UTF-8 in literal string".to_owned(),
                    })?;
                self.bump();
                return Ok(s);
            }
            if b == b'\n' {
                return self.err("unterminated literal string before newline");
            }
            self.bump();
        }
        self.err("unterminated literal string")
    }

    fn parse_array(&mut self) -> Result<Value, ParseError> {
        if self.bump() != Some(b'[') {
            return self.err("expected '['");
        }
        let mut items = Vec::new();
        loop {
            self.skip_ws_and_comments();
            if self.peek() == Some(b']') {
                self.bump();
                return Ok(Value::Array(items));
            }
            items.push(self.parse_value()?);
            self.skip_ws_and_comments();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b']') => {
                    self.bump();
                    return Ok(Value::Array(items));
                }
                Some(other) => {
                    return self.err(format!(
                        "expected ',' or ']' in array, found '{}'",
                        other as char
                    ));
                }
                None => return self.err("unterminated array"),
            }
        }
    }

    fn parse_inline_table(&mut self) -> Result<Value, ParseError> {
        if self.bump() != Some(b'{') {
            return self.err("expected '{'");
        }
        let mut table = BTreeMap::new();
        loop {
            self.skip_ws_and_comments();
            if self.peek() == Some(b'}') {
                self.bump();
                return Ok(Value::Table(table));
            }
            let key_path = self.parse_key_path()?;
            self.skip_inline_ws();
            if self.bump() != Some(b'=') {
                return self.err("expected '=' inside inline table");
            }
            self.skip_inline_ws();
            let val = self.parse_value()?;
            insert_dotted_key(&mut table, &key_path, val, self.line)?;
            self.skip_ws_and_comments();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b'}') => {
                    self.bump();
                    return Ok(Value::Table(table));
                }
                Some(other) => {
                    return self.err(format!(
                        "expected ',' or '}}' in inline table, found '{}'",
                        other as char
                    ));
                }
                None => return self.err("unterminated inline table"),
            }
        }
    }

    fn parse_bool(&mut self) -> Result<Value, ParseError> {
        if self.bytes[self.pos..].starts_with(b"true") {
            self.pos += 4;
            return Ok(Value::Bool(true));
        }
        if self.bytes[self.pos..].starts_with(b"false") {
            self.pos += 5;
            return Ok(Value::Bool(false));
        }
        self.err("invalid boolean literal")
    }

    fn parse_int(&mut self) -> Result<Value, ParseError> {
        let start = self.pos;
        if matches!(self.peek(), Some(b'+') | Some(b'-')) {
            self.bump();
        }
        // Standard TOML 1.0 prefixed unsigned integers (`0x` hex, `0o` octal, `0b` binary),
        // e.g. `hash = 0x32a82e0a` in `deny.toml` (`[[licenses.clarify]]`).
        if self.pos == start && self.peek() == Some(b'0') {
            let radix = match self.peek_next() {
                Some(b'x' | b'X') => Some(16u32),
                Some(b'o' | b'O') => Some(8u32),
                Some(b'b' | b'B') => Some(2u32),
                _ => None,
            };
            if let Some(base) = radix {
                self.bump();
                self.bump();
                let digits_start = self.pos;
                while let Some(b) = self.peek() {
                    let is_digit = match base {
                        16 => b.is_ascii_hexdigit() || b == b'_',
                        8 => matches!(b, b'0'..=b'7' | b'_'),
                        2 => matches!(b, b'0' | b'1' | b'_'),
                        _ => false,
                    };
                    if is_digit {
                        self.bump();
                    } else {
                        break;
                    }
                }
                let raw_digits =
                    std::str::from_utf8(&self.bytes[digits_start..self.pos]).map_err(|_| {
                        ParseError {
                            line: self.line,
                            message: "invalid UTF-8 in radix integer".to_owned(),
                        }
                    })?;
                let cleaned = raw_digits.replace('_', "");
                if cleaned.is_empty() {
                    return self.err("expected digits after radix prefix");
                }
                return i64::from_str_radix(&cleaned, base)
                    .map(Value::Int)
                    .map_err(|_| ParseError {
                        line: self.line,
                        message: format!("invalid base-{base} integer literal '{raw_digits}'"),
                    });
            }
        }
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || b == b'_' {
                self.bump();
            } else {
                break;
            }
        }
        let raw = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| ParseError {
            line: self.line,
            message: "invalid UTF-8 in integer".to_owned(),
        })?;
        // Also tolerate floats if encountered in deny.toml (e.g. confidence-threshold = 0.9)
        if self.peek() == Some(b'.') {
            self.bump();
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() || b == b'_' {
                    self.bump();
                } else {
                    break;
                }
            }
            let raw_float =
                std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| ParseError {
                    line: self.line,
                    message: "invalid UTF-8 in float".to_owned(),
                })?;
            return Ok(Value::Str(raw_float.to_owned()));
        }
        let cleaned = raw.replace('_', "");
        cleaned
            .parse::<i64>()
            .map(Value::Int)
            .map_err(|_| ParseError {
                line: self.line,
                message: format!("invalid integer literal '{raw}'"),
            })
    }
}

fn ensure_table(
    root: &mut BTreeMap<String, Value>,
    path: &[String],
    line: usize,
) -> Result<(), ParseError> {
    let mut cur = root;
    for seg in path {
        let entry = cur
            .entry(seg.clone())
            .or_insert_with(|| Value::Table(BTreeMap::new()));
        cur = match entry {
            Value::Table(map) => map,
            Value::Array(items) => match items.last_mut() {
                Some(Value::Table(map)) => map,
                _ => {
                    return Err(ParseError {
                        line,
                        message: format!("segment '{seg}' is an array without a table element"),
                    });
                }
            },
            _ => {
                return Err(ParseError {
                    line,
                    message: format!("segment '{seg}' conflicts with non-table value"),
                });
            }
        };
    }
    Ok(())
}

fn push_array_table(
    root: &mut BTreeMap<String, Value>,
    path: &[String],
    line: usize,
) -> Result<(), ParseError> {
    let Some((last, prefix)) = path.split_last() else {
        return Err(ParseError {
            line,
            message: "empty array-of-tables path".to_owned(),
        });
    };
    let parent = resolve_active_table_mut(root, prefix, line)?;
    let entry = parent
        .entry(last.clone())
        .or_insert_with(|| Value::Array(Vec::new()));
    match entry {
        Value::Array(items) => {
            items.push(Value::Table(BTreeMap::new()));
            Ok(())
        }
        _ => Err(ParseError {
            line,
            message: format!("array-of-tables '{last}' conflicts with non-array value"),
        }),
    }
}

fn resolve_active_table_mut<'a>(
    root: &'a mut BTreeMap<String, Value>,
    path: &[String],
    line: usize,
) -> Result<&'a mut BTreeMap<String, Value>, ParseError> {
    let mut cur = root;
    for seg in path {
        let entry = cur
            .entry(seg.clone())
            .or_insert_with(|| Value::Table(BTreeMap::new()));
        cur = match entry {
            Value::Table(map) => map,
            Value::Array(items) => match items.last_mut() {
                Some(Value::Table(map)) => map,
                _ => {
                    return Err(ParseError {
                        line,
                        message: format!("segment '{seg}' is not a table array"),
                    });
                }
            },
            _ => {
                return Err(ParseError {
                    line,
                    message: format!("segment '{seg}' is not a table"),
                });
            }
        };
    }
    Ok(cur)
}

fn insert_dotted_key(
    table: &mut BTreeMap<String, Value>,
    key_path: &[String],
    val: Value,
    line: usize,
) -> Result<(), ParseError> {
    let Some((last, prefix)) = key_path.split_last() else {
        return Err(ParseError {
            line,
            message: "empty key path".to_owned(),
        });
    };
    let mut cur = table;
    for seg in prefix {
        let entry = cur
            .entry(seg.clone())
            .or_insert_with(|| Value::Table(BTreeMap::new()));
        cur = match entry {
            Value::Table(map) => map,
            _ => {
                return Err(ParseError {
                    line,
                    message: format!("dotted key prefix '{seg}' conflicts with non-table"),
                });
            }
        };
    }
    if cur.contains_key(last) {
        return Err(ParseError {
            line,
            message: format!("duplicate key '{last}'"),
        });
    }
    cur.insert(last.clone(), val);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tables_arrays_inline_tables_and_dotted_keys() {
        let src = r#"
# comment
[meta]
active_milestone = "M0"

[[milestone]]
milestone = "M0"
max_main_crates = 12
bins = [["xtask", "xtask"], ["fdcare-cli", "fdcare"]]
crates.main = ["xtask", "fdcare-core"]
crates.ingest = ["fdcare-ingest"]

[target.'cfg(unix)'.dependencies]
foo = { path = "../foo", default-features = false }
"#;
        let doc = parse(src).expect("valid TOML must parse");
        assert_eq!(
            doc.get_path(&["meta", "active_milestone"])
                .and_then(Value::as_str),
            Some("M0")
        );
        let milestones = doc
            .get("milestone")
            .and_then(Value::as_array)
            .expect("milestone array");
        assert_eq!(milestones.len(), 1);
        assert_eq!(
            milestones[0]
                .get_path(&["crates", "main"])
                .and_then(Value::as_array)
                .map(|a| a.len()),
            Some(2)
        );
        assert_eq!(
            doc.get_path(&[
                "target",
                "cfg(unix)",
                "dependencies",
                "foo",
                "default-features"
            ])
            .and_then(Value::as_bool),
            Some(false)
        );
    }

    #[test]
    fn rejects_unterminated_string() {
        let err = parse("[toolchain]\nchannel = \"nightly\n").expect_err("must reject");
        assert_eq!(err.line, 2);
    }

    #[test]
    fn parses_hex_octal_binary_integers_including_deny_clarify_hash() {
        let src = r#"
[[licenses.clarify]]
name = "asupersync"
version = "=0.7.0"
license-files = [
    { path = "LICENSE", hash = 0x32a82e0a },
]

[bits]
oct = 0o755
bin = 0b1010_0101
"#;
        let doc = parse(src).expect("radix ints must parse");
        let clarify = doc
            .get_path(&["licenses", "clarify"])
            .and_then(Value::as_array)
            .expect("clarify array");
        let files = clarify[0]
            .get("license-files")
            .and_then(Value::as_array)
            .expect("license-files");
        assert_eq!(
            files[0].get("hash").and_then(Value::as_int),
            Some(0x32a8_2e0a)
        );
        assert_eq!(
            doc.get_path(&["bits", "oct"]).and_then(Value::as_int),
            Some(0o755)
        );
        assert_eq!(
            doc.get_path(&["bits", "bin"]).and_then(Value::as_int),
            Some(0b1010_0101)
        );
        assert!(parse("bad = 0x\n").is_err());
    }
}
