//! Custody that counts cannot see, and words an agent may not use.

use std::cell::OnceCell;

use fdcare_claim::envelope::JsonObject;
use fdcare_claim::noclaim::NoClaimLexicon;
use fdcare_core::registry::Milestone;
use fdcare_core::time::DcInstant;
use fdcare_world::custody::{
    NoopCustodyTraceSink, check_custody_schedule, evaluate_count_only_control,
};
use fdcare_world::registers::{CustodyEvent, RegisterPayload, build_s0_s1_s2_schedules};

use crate::json::{Answer, Fault, array, fault, flag, int, object, string, text, whole};

/// When the third person leaves the unrefrigerated bay, in hours from the start of the schedule.
const LEAVES_AT: i64 = 36;
const HOUR: i64 = 3_600_000_000;
const START: i64 = 1_700_000_000_000_000;

/// The project's three-day, four-person schedule, with the third person waiting `ambient` hours and,
/// if `swap` is set, two wristbands exchanged. Both checks read the same events.
pub fn custody(ask: &JsonObject) -> Result<Answer, Fault> {
    let ambient: i64 = whole(ask, "ambient")?;
    if !(1..LEAVES_AT).contains(&ambient) {
        return Err(Fault("ambient must be between 1 and 35 hours".to_owned()));
    }
    let [clean, _, swapped] = build_s0_s1_s2_schedules();
    let mut schedule = if flag(ask, "swap") { swapped } else { clean };
    for event in schedule.days.iter_mut().flat_map(|day| &mut day.events) {
        if let RegisterPayload::Custody(CustodyEvent::IntakeUnit { location, at, .. }) = event
            && !location.refrigerated
        {
            *at = DcInstant::from_micros(START + (LEAVES_AT - ambient) * HOUR);
        }
    }
    let count = evaluate_count_only_control(&schedule);
    let each = check_custody_schedule(&schedule, &mut NoopCustodyTraceSink);
    Ok(object([
        ("countPassed", Answer::Bool(count.passed)),
        (
            "days",
            array(count.daily_tuples.iter().map(|d| {
                array([int(d.intake), int(d.disposed), int(d.occupancy), int(d.refrigerated)])
            })),
        ),
        ("passed", Answer::Bool(each.passed)),
        ("codes", array(each.refusal_codes.iter().map(|&c| int(c)))),
        ("hours", int(each.ex1_body_hours)),
    ]))
}

thread_local! {
    static LEXICON: OnceCell<Result<NoClaimLexicon, String>> = const { OnceCell::new() };
}

pub fn words(ask: &JsonObject) -> Result<Answer, Fault> {
    let said = text(ask, "text")?;
    LEXICON.with(|slot| {
        let lexicon = slot
            .get_or_init(|| {
                NoClaimLexicon::from_registry_toml(
                    include_str!("../../../../registries/no_claim_words.toml"),
                    Milestone::M0,
                )
                .map_err(|e| e.to_string())
            })
            .as_ref()
            .map_err(fault)?;
        let hits = lexicon.check_text_all(said).into_iter().map(|hit| {
            object([
                ("rule", string(hit.word_id)),
                ("phrase", string(hit.phrase)),
                // Offsets into UTF-8; the page wants UTF-16 for its own strings.
                ("start", int(utf16(said, hit.byte_offset))),
                ("end", int(utf16(said, hit.byte_end))),
                ("instead", array(hit.permitted.into_iter().map(string))),
            ])
        });
        Ok(object([
            ("hits", array(hits)),
            (
                "receipt",
                lexicon
                    .check_text(said)
                    .map_or(Answer::Null, |r| string(r.text_digest.to_hex())),
            ),
        ]))
    })
}

fn utf16(text: &str, byte: usize) -> usize {
    text.get(..byte).map_or(0, |head| head.encode_utf16().count())
}
