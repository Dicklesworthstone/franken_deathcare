//! Read-only view of the L-05 registry. Do not install these rows as G-UU authority.

use fdcare_claim::lift::refclass::RefClassStatus;
use fdcare_claim::{RefClassId, RefClassRecord, RefClassRegistry};

use super::{Digest32, JsonValue, Refuse, fdcare_cmd, int, object, s, strs};

// Only a reviewed, build-pinned edition can populate the catalogue. OPEN-CLAIM-2
// supplies none at M0. Never search the working directory or the Sim lab.
const REGISTERED: Option<Edition<'static>> = None;

/// The review covers the entire L-05 document (including the parameter choices)
/// and the retained inputs, in canonical class-id order.
struct Edition<'a> {
    registry: &'a str,
    inputs: &'a [Input<'a>],
    reviewed_digest: Digest32,
}

/// Independently retained cohort facts. A source name alone is insufficient for
/// reproducing the population, period, size and units of a particular cohort.
#[derive(Clone, Copy)]
struct Input<'a> {
    id: &'a str,
    source_document: &'a str,
    bytes: &'a [u8],
    evidence: &'a [&'a str],
    population: &'a str,
    period: &'a str,
    n: u32,
    unit: &'a str,
}

fn digest(registry: &str, inputs: &[Input<'_>]) -> Digest32 {
    // Fixed-width digests bind the exact L-05 bytes, each retained source and
    // its unit (the only displayed value not in the document or source digest).
    let mut material = Digest32::blake3(registry.as_bytes()).to_hex();
    for input in inputs {
        material.push_str(&Digest32::blake3(input.bytes).to_hex());
        material.push_str(&Digest32::blake3(input.unit.as_bytes()).to_hex());
    }
    Digest32::blake3(material.as_bytes())
}

pub(super) struct Catalogue<'a> {
    pub(super) digest: Digest32,
    registry: RefClassRegistry,
    inputs: &'a [Input<'a>],
}

pub(super) struct Row {
    pub(super) summary: String,
    pub(super) data: JsonValue,
}

fn invalid() -> Refuse {
    Refuse::new(
        346,
        "reference-class edition does not match its reviewed evidence",
    )
}

impl<'a> Catalogue<'a> {
    pub(super) fn registered() -> Result<Self, Refuse> {
        Self::open(REGISTERED)
    }

    fn open(edition: Option<Edition<'a>>) -> Result<Self, Refuse> {
        let Some(edition) = edition else {
            return Ok(Self {
                digest: Digest32::blake3(b""),
                registry: RefClassRegistry::default(),
                inputs: &[],
            });
        };
        let registry = RefClassRegistry::parse(edition.registry).map_err(|_| invalid())?;
        if registry.len() != edition.inputs.len()
            || digest(edition.registry, edition.inputs) != edition.reviewed_digest
        {
            return Err(invalid());
        }
        for (record, input) in registry.iter().zip(edition.inputs) {
            // No verification witness is registered. Internal inspection does
            // not confer verification, disclosure, calibration or decision use.
            if record.status != RefClassStatus::Unverified
                || record.id.as_str() != input.id
                || record.source_document != input.source_document
                || record.source_e_ids != input.evidence
                || record.period != input.period
                || record.population != input.population
                || record.n != input.n
                || input.bytes.is_empty()
                || input.unit.trim().is_empty()
            {
                return Err(invalid());
            }
        }
        Ok(Self {
            digest: edition.reviewed_digest,
            registry,
            inputs: edition.inputs,
        })
    }

    pub(super) fn ids(&self) -> impl Iterator<Item = &str> {
        self.registry.iter().map(|r| r.id.as_str())
    }

    pub(super) fn inspect(&self, id: &str) -> Result<Row, Refuse> {
        let record = RefClassId::parse(id)
            .ok()
            .and_then(|key| self.registry.get(&key))
            .ok_or_else(|| {
                Refuse::new(346, "unknown reference class; use refclass list")
                    .fix(fdcare_cmd("refclass list", Vec::new()))
            })?;
        // open() checks the inputs against the registry's canonical ID order.
        let i = self
            .inputs
            .binary_search_by(|source| source.id.cmp(id))
            .map_err(|_| invalid())?;
        Ok(Row::inspect(record, &self.inputs[i]))
    }
}

impl Row {
    fn inspect(record: &RefClassRecord, input: &Input<'_>) -> Self {
        Self {
            summary: format!(
                "{}  {}  n={}  {}  {}  {}  inspection only\n",
                record.id,
                record.population,
                record.n,
                record.period,
                input.unit,
                record.status.as_str()
            ),
            data: object(vec![
                ("id", s(record.id.as_str())),
                ("domain", s(&record.domain)),
                ("population", s(&record.population)),
                ("period", s(&record.period)),
                ("n", int(record.n)),
                ("unit", s(input.unit)),
                ("inclusion_rule", s(&record.inclusion_rule)),
                (
                    "similarity_justification",
                    s(&record.similarity_justification),
                ),
                ("status", s(record.status.as_str())),
                ("epsilon_bps", int(record.epsilon_bps)),
                (
                    "ref_mean_multiplier_bps",
                    int(record.ref_mean_multiplier_bps),
                ),
                ("ref_std_multiplier_bps", int(record.ref_std_multiplier_bps)),
                ("source_document", s(&record.source_document)),
                (
                    "source_e_ids",
                    strs(record.source_e_ids.iter().map(String::as_str)),
                ),
                ("source_blake3", s(Digest32::blake3(input.bytes).to_hex())),
                ("decision_grade", JsonValue::Bool(false)),
                ("calibration_admissible", JsonValue::Bool(false)),
                ("disclosure_admissible", JsonValue::Bool(false)),
            ]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A parser and projection control only. Use the existing lab's own input
    // and bytes, never as a registered class or as evidence for a real cohort.
    const LAB: &str = include_str!("../../../fdcare-runtime/lab/atlas_inventory.toml");
    const SITE: Input<'_> = Input {
        id: "REFCLASS-SYNTHETIC-DENSITY",
        source_document: "crates/fdcare-runtime/lab/atlas.rs",
        bytes: include_bytes!("../../../fdcare-runtime/lab/atlas.rs"),
        evidence: &["S-2"],
        population: "lawn",
        period: "synthetic-skeleton-v1",
        n: 1,
        unit: "places",
    };

    fn sample<'a>(registry: &'a str, inputs: &'a [Input<'a>]) -> Edition<'a> {
        Edition {
            registry,
            inputs,
            reviewed_digest: digest(registry, inputs),
        }
    }

    #[test]
    fn registered_set_is_empty_and_unknown_id_points_back_to_list() {
        let empty = Catalogue::registered().unwrap();
        assert_eq!(empty.digest, Digest32::blake3(b""));
        assert_eq!(empty.ids().count(), 0);
        for id in [SITE.id, "REFCLASS-UNKNOWN", "missing"] {
            let Err(error) = empty.inspect(id) else {
                panic!("unexpected registered class")
            };
            assert_eq!(error.code, 346);
            let fix = error.fix.unwrap();
            assert_eq!(fix.verb, "refclass list");
            assert!(fix.argv.is_empty());
        }
    }

    #[test]
    fn isolated_lab_read_conveys_no_authority() {
        let lab = Catalogue::open(Some(sample(LAB, &[SITE]))).unwrap();
        assert_eq!(lab.ids().collect::<Vec<_>>(), [SITE.id]);
        let view = lab.inspect(SITE.id).unwrap();
        assert!(view.summary.contains("unverified  inspection only"));
        let fields = view.data.as_object().unwrap();
        for (key, value) in [
            ("id", SITE.id),
            ("population", "lawn"),
            ("n", "1"),
            ("period", SITE.period),
            ("unit", "places"),
            ("status", "unverified"),
            ("source_document", SITE.source_document),
            ("epsilon_bps", "500"),
        ] {
            assert_eq!(fields.get(key), Some(&s(value)));
        }
        assert_eq!(fields.get("source_e_ids"), Some(&strs(["S-2"])));
        assert_eq!(
            fields.get("source_blake3"),
            Some(&s(Digest32::blake3(SITE.bytes).to_hex()))
        );
        for key in [
            "decision_grade",
            "calibration_admissible",
            "disclosure_admissible",
        ] {
            assert_eq!(fields.get(key), Some(&JsonValue::Bool(false)));
        }
        assert!(lab.inspect("REFCLASS-UNRELATED").is_err());
        assert!(Catalogue::registered().unwrap().inspect(SITE.id).is_err());
    }

    #[test]
    fn reject_unreviewed_or_changed_input_and_parameter_drift() {
        let pinned = digest(LAB, &[SITE]);
        let changed = LAB.replace("epsilon_bps = 500", "epsilon_bps = 501");
        for (registry, inputs) in [
            (LAB, &[][..]),
            (LAB, &[Input { bytes: b"", ..SITE }]),
            (
                LAB,
                &[Input {
                    bytes: &SITE.bytes[1..],
                    ..SITE
                }],
            ),
            (
                LAB,
                &[Input {
                    unit: "sites",
                    ..SITE
                }],
            ),
            (changed.as_str(), &[SITE]),
        ] {
            let input = Edition {
                registry,
                inputs,
                reviewed_digest: pinned,
            };
            assert!(Catalogue::open(Some(input)).is_err());
        }
    }

    #[test]
    fn reject_mismatched_cohorts_duplicates_and_unwitnessed_verification() {
        // Recompute the digest each time to exercise the independent linkage checks.
        for input in [
            Input {
                id: "REFCLASS-OTHER",
                ..SITE
            },
            Input {
                period: "another-period",
                ..SITE
            },
            Input { n: 2, ..SITE },
            Input { unit: " ", ..SITE },
            Input {
                population: "another population",
                ..SITE
            },
            Input {
                evidence: &["S-1"],
                ..SITE
            },
            Input {
                source_document: "other.rs",
                ..SITE
            },
            Input { bytes: &[], ..SITE },
        ] {
            assert!(Catalogue::open(Some(sample(LAB, &[input]))).is_err());
        }
        let verified = LAB.replace("unverified", "verified");
        assert!(Catalogue::open(Some(sample(&verified, &[SITE]))).is_err());
        let duplicate = format!(
            "{LAB}\n[[refclass]]{}",
            LAB.split_once("[[refclass]]").unwrap().1
        );
        assert!(Catalogue::open(Some(sample(&duplicate, &[SITE, SITE]))).is_err());
    }
}
