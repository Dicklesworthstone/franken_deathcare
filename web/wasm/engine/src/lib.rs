//! The website's bridge to the project's kernels. The page writes a JSON request into `input`, calls
//! `run`, and reads a JSON answer at `output`. Every number in an answer comes from a project crate;
//! this file only translates.

mod day;
mod demand;
mod json;
mod law;
mod plan;
mod watch;

use fdcare_claim::envelope::{JsonObject, parse_json_bounded};

pub use json::{Answer, Fault};

const MAX_REQUEST: usize = 256 * 1024;

fn dispatch(op: &str, ask: &JsonObject) -> Result<Answer, Fault> {
    match op {
        "plan" => plan::plan(ask),
        "desk" => plan::desk(ask),
        "day" => day::day(ask),
        "route" => day::route(ask),
        "nowcast" => demand::nowcast(ask),
        "custody" => watch::custody(ask),
        "words" => watch::words(ask),
        "florida" => law::florida(ask),
        "texas" => law::texas(ask),
        "clock" => law::clock(ask),
        other => Err(Fault(format!("unknown request '{other}'"))),
    }
}

/// Answers one request. A fault comes back as `{"error": "..."}` with the kernel's own words.
#[must_use]
pub fn answer(request: &str) -> String {
    let result = parse_json_bounded(request, MAX_REQUEST)
        .map_err(|e| Fault(e.to_string()))
        .and_then(|value| {
            let ask = value
                .as_object()
                .ok_or_else(|| Fault("expected an object".to_owned()))?;
            dispatch(json::text(ask, "op")?, ask)
        });
    let value = result.unwrap_or_else(|Fault(message)| json::object([("error", json::string(message))]));
    let mut out = String::new();
    value.encode_json(&mut out);
    out
}

/// The three exports. The page owns no pointer it was not handed here, and every buffer lives in
/// this module, so nothing dereferences a raw pointer.
#[allow(unsafe_code)]
mod exports {
    use std::cell::RefCell;

    thread_local! {
        static REQUEST: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
        static ANSWER: RefCell<String> = const { RefCell::new(String::new()) };
    }

    /// Makes room for a request of `len` bytes and returns where to write it.
    #[unsafe(no_mangle)]
    pub extern "C" fn input(len: usize) -> *mut u8 {
        REQUEST.with_borrow_mut(|buffer| {
            buffer.clear();
            buffer.resize(len.min(super::MAX_REQUEST), 0);
            buffer.as_mut_ptr()
        })
    }

    /// Answers the request in `input` and returns the length of the answer.
    #[unsafe(no_mangle)]
    pub extern "C" fn run() -> usize {
        let answer = REQUEST.with_borrow(|bytes| super::answer(&String::from_utf8_lossy(bytes)));
        ANSWER.with_borrow_mut(|slot| {
            *slot = answer;
            slot.len()
        })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn output() -> *const u8 {
        ANSWER.with_borrow(|answer| answer.as_ptr())
    }
}

#[cfg(test)]
mod tests {
    use super::answer;

    fn has(request: &str, parts: &[&str]) {
        let got = answer(request);
        for part in parts {
            assert!(got.contains(part), "{request}\n  gave {got}\n  without {part}");
        }
    }

    #[test]
    fn known_answers() {
        // KA-DC-28: four standard cases on two cold retorts.
        has(
            r#"{"op":"day","jobs":[{"id":"a","ready":0},{"id":"b","ready":0},{"id":"c","ready":0},{"id":"d","ready":0}]}"#,
            &["\"makespan\":285", "\"evaluated\":"],
        );
        // Florida's worked example: $4,350 by item against $4,160 pooled.
        has(
            r#"{"op":"florida","services":400000,"items":[{"retail":300000,"cost":100000},{"retail":100000,"cost":60000}],"advances":0,"contracts":200}"#,
            &["\"perItem\":", "\"cohort\":"],
        );
        // KAT-DC-08: $10,000 paid, $600 earned, ordinary cancellation.
        has(
            r#"{"op":"texas","payments":[1000000],"price":1000000,"earnings":60000,"cancel":"standard"}"#,
            &["\"deposited\":900000", "\"refund\":930000"],
        );
        // The same daily counts, with one person left out for 30 hours.
        has(r#"{"op":"custody","ambient":30,"swap":false}"#, &["\"countPassed\":true", "\"passed\":false", "122"]);
        has(r#"{"op":"custody","ambient":18,"swap":false}"#, &["\"countPassed\":true", "\"passed\":true"]);
        has(r#"{"op":"custody","ambient":18,"swap":true}"#, &["\"countPassed\":true", "\"passed\":false", "121"]);
        has(r#"{"op":"nope"}"#, &["\"error\""]);
        has("[]", &["\"error\""]);
    }
}
