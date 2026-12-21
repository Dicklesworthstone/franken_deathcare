//! Finishing a count that is still coming in (`fdcare_world::demand::revision`).

use fdcare_claim::envelope::{JsonObject, JsonValue};
use fdcare_core::count::CountCell;
use fdcare_core::units::ExactRational;
use fdcare_world::demand::chain_ladder::TriangleRow;
use fdcare_world::demand::revision::{
    RevisionProjection, RevisionRateEstimate, fit_revision_baseline,
};

use crate::json::{Answer, Fault, array, fault, float, int, list, object, rows, string, text};

fn ratio(value: ExactRational) -> f64 {
    value.num() as f64 / value.den() as f64
}

/// `rows[i].counts[k]` is what the agency reported for cohort `i` at its `k`th report. The fit uses
/// every pair of neighboring reports; each row is then carried forward to the last one.
pub fn nowcast(ask: &JsonObject) -> Result<Answer, Fault> {
    let mut triangle = Vec::new();
    for row in rows(ask, "rows")? {
        let counts = list(row, "counts")?
            .iter()
            .map(|c| match c {
                JsonValue::Null => Ok(None),
                other => other
                    .as_u64()
                    .map(|n| Some(CountCell::Observed(n)))
                    .ok_or_else(|| Fault("counts must be whole numbers or null".to_owned())),
            })
            .collect::<Result<Vec<_>, _>>()?;
        triangle.push(TriangleRow {
            cell: text(row, "id")?.to_owned(),
            counts,
        });
    }
    let fit = fit_revision_baseline(&triangle).map_err(fault)?;
    let factors = fit.factors.iter().map(|f| match f.estimate {
        RevisionRateEstimate::Estimated { additions, removals } => object([
            ("pairs", int(f.observed_pairs)),
            ("added", float(ratio(additions))),
            ("removed", float(ratio(removals))),
        ]),
        _ => JsonValue::Null,
    });
    let projected = fit.rows.iter().map(|row| match &row.projection {
        RevisionProjection::Estimated {
            observed_at_lag,
            observed,
            ultimate,
            steps,
            ..
        } => object([
            ("id", string(row.cell.clone())),
            ("lag", int(*observed_at_lag)),
            ("observed", int(*observed)),
            ("final", float(ratio(*ultimate))),
            ("steps", array(steps.iter().map(|s| float(ratio(s.projected))))),
        ]),
        RevisionProjection::Unavailable(_) => object([("id", string(row.cell.clone()))]),
    });
    Ok(object([("factors", array(factors)), ("rows", array(projected))]))
}
