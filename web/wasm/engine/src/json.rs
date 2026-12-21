//! Reading requests and building answers with the project's own JSON types.

use fdcare_claim::envelope::{JsonObject, JsonValue};

pub type Answer = JsonValue;

/// Anything that stops a request: a malformed field, or a kernel's refusal in its own words.
#[derive(Debug)]
pub struct Fault(pub String);

pub fn fault(error: impl std::fmt::Display) -> Fault {
    Fault(error.to_string())
}

fn missing(key: &str) -> Fault {
    Fault(format!("missing or malformed '{key}'"))
}

pub fn text<'a>(ask: &'a JsonObject, key: &str) -> Result<&'a str, Fault> {
    ask.get(key).and_then(JsonValue::as_str).ok_or_else(|| missing(key))
}

pub fn number(ask: &JsonObject, key: &str) -> Result<f64, Fault> {
    ask.get(key).and_then(JsonValue::as_f64).ok_or_else(|| missing(key))
}

pub fn whole<T: TryFrom<i64>>(ask: &JsonObject, key: &str) -> Result<T, Fault> {
    ask.get(key)
        .and_then(JsonValue::as_i64)
        .and_then(|n| T::try_from(n).ok())
        .ok_or_else(|| missing(key))
}

pub fn flag(ask: &JsonObject, key: &str) -> bool {
    ask.get(key).and_then(JsonValue::as_bool).unwrap_or(false)
}

pub fn list<'a>(ask: &'a JsonObject, key: &str) -> Result<&'a [JsonValue], Fault> {
    ask.get(key).and_then(JsonValue::as_array).ok_or_else(|| missing(key))
}

pub fn rows<'a>(ask: &'a JsonObject, key: &'a str) -> Result<Vec<&'a JsonObject>, Fault> {
    list(ask, key)?
        .iter()
        .map(|v| v.as_object().ok_or_else(|| missing(key)))
        .collect()
}

pub fn object<const N: usize>(entries: [(&str, JsonValue); N]) -> JsonValue {
    let mut out = JsonObject::new();
    for (key, value) in entries {
        out.insert(key, value);
    }
    JsonValue::Object(out)
}

pub fn array(items: impl IntoIterator<Item = JsonValue>) -> JsonValue {
    JsonValue::Array(items.into_iter().collect())
}

pub fn string(value: impl Into<String>) -> JsonValue {
    JsonValue::Str(value.into())
}

pub fn float(value: f64) -> JsonValue {
    if value.is_finite() { JsonValue::Float(value) } else { JsonValue::Null }
}

/// An integer the page can hold exactly; anything larger is a fault in the request's scale.
pub fn int<T: TryInto<i64>>(value: T) -> JsonValue {
    value.try_into().map_or(JsonValue::Null, JsonValue::Int)
}
