//! Integration & gate tests for `BD-025`: `GATE-UNIT-01` and `e2e:units-refuse`.
//!
//! Pure `std`-only, `#![forbid(unsafe_code)]`, zero external dependencies.
//! Writes the structured planted-refusal log to `target/test-logs/units-refuse.jsonl`
//! with expected vs observed refusal code per planted operation (no personal data).

#![forbid(unsafe_code)]

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use fdcare_core::money::{
    AsOfInstant, Compounding, DayCount, FaUnitRef, FxClaim, FxKind, GuaranteeKind, Money,
    MoneyBasis, MoneyOf, PositiveMoney, PriceLevel, RateClaim, RateSource, Rounding, RoundingRule,
    SourceDocRef, TaggedMoney, TaxBasis, TrustCarryingKind, round_rational_i128,
};
use fdcare_core::units::{
    AreaBasis, BoundEval, BoundIndeterminate, Channel, ClockKind, ComparableBase, ConversionCard,
    CountOf, DataVintage, DeathBasis, DialectRow, EntitySupport, ExactInterval, ExactQty,
    ExactRational, PopVintage, QuantityKind, RouteVintage, RoutingLane, SpatialSupport,
    SupportDescriptor, TaggedQty, TempScale, TemperatureReading, TemporalSupport, UnitRef,
    UnitRefusal, constants, convert_with_ad_hoc_factor, weighted_mean_ratio,
};

fn units_refuse_log_path() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(&manifest_dir);
    workspace_root
        .join("target")
        .join("test-logs")
        .join("units-refuse.jsonl")
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn ts(sec: i64) -> AsOfInstant {
    AsOfInstant::from_micros(sec * 1_000_000)
}

fn uref(code: &str) -> UnitRef {
    UnitRef::new(code, 0).expect("valid unit ref")
}

fn qty(dec: &str, unit: &str) -> ExactQty {
    ExactQty::parse_decimal(dec, uref(unit)).expect("valid exact qty")
}

fn support_county_month(county: &str, year: i16, month: u8) -> SupportDescriptor {
    SupportDescriptor {
        spatial: SpatialSupport::County(county.to_string()),
        entity: EntitySupport::Facility("FAC-001".to_string()),
        temporal: TemporalSupport::CalendarMonth { year, month },
    }
}

fn tq(dec: &str, unit: &str, kind: QuantityKind, support: SupportDescriptor) -> TaggedQty {
    TaggedQty {
        value: qty(dec, unit),
        kind,
        support,
    }
}

fn money_basis(of: MoneyOf, sec: i64) -> MoneyBasis {
    MoneyBasis::new(of, PriceLevel::Nominal, TaxBasis::PreTax, ts(sec))
}

struct PlantedOp {
    case_id: &'static str,
    category: &'static str,
    expected_code: u16,
    expected_guard: &'static str,
    outcome: Result<(), UnitRefusal>,
}

fn build_planted_operations() -> Vec<PlantedOp> {
    let sup_a = support_county_month("48201", 2026, 1);
    let t1 = 1_767_225_600_i64;
    let t2 = 1_769_904_000_i64;
    let usd = FaUnitRef::usd();
    let cad = FaUnitRef::cad();
    let eur = FaUnitRef::eur();
    let r2 = Rounding::new(RoundingRule::HalfEven, 2, "gate.unit01").unwrap();
    let r3 = Rounding::new(RoundingRule::HalfEven, 3, "gate.unit01").unwrap();

    let deaths_res_v1 = QuantityKind::Deaths {
        basis: DeathBasis::Residence,
        vintage: DataVintage::new("wonder-2025-12").unwrap(),
        pop: Some(PopVintage::new("census-2024").unwrap()),
    };
    let deaths_occ_v1 = QuantityKind::Deaths {
        basis: DeathBasis::Occurrence,
        vintage: DataVintage::new("wonder-2025-12").unwrap(),
        pop: Some(PopVintage::new("census-2024").unwrap()),
    };
    let deaths_res_v2 = QuantityKind::Deaths {
        basis: DeathBasis::Residence,
        vintage: DataVintage::new("wonder-2026-03").unwrap(),
        pop: Some(PopVintage::new("census-2024").unwrap()),
    };
    let deaths_res_pop2 = QuantityKind::Deaths {
        basis: DeathBasis::Residence,
        vintage: DataVintage::new("wonder-2025-12").unwrap(),
        pop: Some(PopVintage::new("census-2025").unwrap()),
    };

    let cases_atneed = QuantityKind::Cases {
        channel: Channel::AtNeed,
        comparable: Some(ComparableBase::new("SCI-347894").unwrap()),
    };
    let cases_preneed = QuantityKind::Cases {
        channel: Channel::MaturedPreneed,
        comparable: Some(ComparableBase::new("SCI-347894").unwrap()),
    };
    let cases_direct = QuantityKind::Cases {
        channel: Channel::DirectBrand,
        comparable: Some(ComparableBase::new("SCI-347894").unwrap()),
    };
    let cases_comp_b = QuantityKind::Cases {
        channel: Channel::AtNeed,
        comparable: Some(ComparableBase::new("SCI-350607").unwrap()),
    };

    let mut ops: Vec<PlantedOp> = Vec::with_capacity(72);

    // ------------------------------------------------------------------------
    // 100 UnregisteredUnit (6 planted ops)
    // ------------------------------------------------------------------------
    ops.push(PlantedOp {
        case_id: "REF100-01",
        category: "dialect_missing_unit",
        expected_code: 100,
        expected_guard: "G-UNIT",
        outcome: DialectRow {
            source: "cdc_wonder".to_string(),
            column: "deaths".to_string(),
            unit: None,
            kind: Some(deaths_res_v1.clone()),
            support: Some(sup_a.clone()),
            zone: Some("America/Chicago".to_string()),
        }
        .ingest_decimal("120")
        .and_then(|r| r.require_registered().map(|_| ())),
    });
    ops.push(PlantedOp {
        case_id: "REF100-02",
        category: "dialect_missing_basis",
        expected_code: 100,
        expected_guard: "G-UNIT",
        outcome: DialectRow {
            source: "cdc_wonder".to_string(),
            column: "deaths".to_string(),
            unit: Some(uref("death")),
            kind: None,
            support: Some(sup_a.clone()),
            zone: Some("America/Chicago".to_string()),
        }
        .ingest_decimal("120")
        .and_then(|r| r.require_registered().map(|_| ())),
    });
    ops.push(PlantedOp {
        case_id: "REF100-03",
        category: "dialect_missing_support",
        expected_code: 100,
        expected_guard: "G-UNIT",
        outcome: DialectRow {
            source: "cdc_wonder".to_string(),
            column: "deaths".to_string(),
            unit: Some(uref("death")),
            kind: Some(deaths_res_v1.clone()),
            support: None,
            zone: Some("America/Chicago".to_string()),
        }
        .ingest_decimal("120")
        .and_then(|r| r.require_registered().map(|_| ())),
    });
    ops.push(PlantedOp {
        case_id: "REF100-04",
        category: "dialect_missing_zone",
        expected_code: 100,
        expected_guard: "G-UNIT",
        outcome: DialectRow {
            source: "cdc_wonder".to_string(),
            column: "deaths".to_string(),
            unit: Some(uref("death")),
            kind: Some(deaths_res_v1.clone()),
            support: Some(sup_a.clone()),
            zone: Some("   ".to_string()),
        }
        .ingest_decimal("120")
        .and_then(|r| r.require_registered().map(|_| ())),
    });
    ops.push(PlantedOp {
        case_id: "REF100-05",
        category: "empty_data_vintage",
        expected_code: 100,
        expected_guard: "G-UNIT",
        outcome: DataVintage::new("   ").map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF100-06",
        category: "empty_source_doc_ref",
        expected_code: 100,
        expected_guard: "G-UNIT",
        outcome: SourceDocRef::new("").map(|_| ()),
    });

    // ------------------------------------------------------------------------
    // 101 BasisMismatch (16 planted ops)
    // ------------------------------------------------------------------------
    ops.push(PlantedOp {
        case_id: "REF101-01",
        category: "deaths_residence_plus_occurrence",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: tq("100", "death", deaths_res_v1.clone(), sup_a.clone())
            .checked_add(&tq("50", "death", deaths_occ_v1.clone(), sup_a.clone()))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-02",
        category: "deaths_mismatched_data_vintage",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: tq("100", "death", deaths_res_v1.clone(), sup_a.clone())
            .checked_add(&tq("100", "death", deaths_res_v2.clone(), sup_a.clone()))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-03",
        category: "deaths_mismatched_pop_vintage",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: tq("100", "death", deaths_res_v1.clone(), sup_a.clone())
            .checked_add(&tq("100", "death", deaths_res_pop2, sup_a.clone()))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-04",
        category: "cases_atneed_plus_matured_preneed",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: tq("20", "case", cases_atneed.clone(), sup_a.clone())
            .checked_add(&tq("10", "case", cases_preneed, sup_a.clone()))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-05",
        category: "cases_atneed_plus_direct_brand",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: tq("20", "case", cases_atneed.clone(), sup_a.clone())
            .checked_add(&tq("10", "case", cases_direct, sup_a.clone()))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-06",
        category: "cases_sci_comparable_base_splice",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: tq("347894", "case", cases_atneed.clone(), sup_a.clone())
            .checked_add(&tq("350607", "case", cases_comp_b, sup_a.clone()))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-07",
        category: "area_legal_plus_gis",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: tq(
            "1000",
            "m2",
            QuantityKind::Area {
                basis: AreaBasis::Legal {
                    instrument: "deed-1998".to_string(),
                },
            },
            sup_a.clone(),
        )
        .checked_add(&tq(
            "1012",
            "m2",
            QuantityKind::Area {
                basis: AreaBasis::Gis {
                    layer: "parcel-2026".to_string(),
                },
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-08",
        category: "drive_time_odbl_vs_tiger",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: QuantityKind::DriveTime {
            lane: RoutingLane::Odbl,
            vintage: RouteVintage::new("route-2026-01").unwrap(),
        }
        .check_combinable(&QuantityKind::DriveTime {
            lane: RoutingLane::Tiger,
            vintage: RouteVintage::new("route-2026-01").unwrap(),
        }),
    });
    ops.push(PlantedOp {
        case_id: "REF101-09",
        category: "drive_time_mismatched_vintage",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: QuantityKind::DriveTime {
            lane: RoutingLane::Odbl,
            vintage: RouteVintage::new("route-2025-01").unwrap(),
        }
        .check_combinable(&QuantityKind::DriveTime {
            lane: RoutingLane::Odbl,
            vintage: RouteVintage::new("route-2026-01").unwrap(),
        }),
    });
    ops.push(PlantedOp {
        case_id: "REF101-10",
        category: "money_gpl_list_plus_collected",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: TaggedMoney::new(
            Money::from_minor(usd.clone(), 500_000),
            money_basis(
                MoneyOf::GplList {
                    gpl_version: "2026-01".to_string(),
                },
                t1,
            ),
        )
        .checked_add(&TaggedMoney::new(
            Money::from_minor(usd.clone(), 420_000),
            money_basis(MoneyOf::Collected, t1),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-11",
        category: "money_gpl_version_mismatch",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: TaggedMoney::new(
            Money::from_minor(usd.clone(), 500_000),
            money_basis(
                MoneyOf::GplList {
                    gpl_version: "2025-01".to_string(),
                },
                t1,
            ),
        )
        .checked_add(&TaggedMoney::new(
            Money::from_minor(usd.clone(), 525_000),
            money_basis(
                MoneyOf::GplList {
                    gpl_version: "2026-01".to_string(),
                },
                t1,
            ),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-12",
        category: "money_statutory_edition_mismatch",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: TaggedMoney::new(
            Money::from_minor(usd.clone(), 50_000),
            money_basis(
                MoneyOf::Statutory {
                    edition: "TX-2025-R1".to_string(),
                },
                t1,
            ),
        )
        .checked_add(&TaggedMoney::new(
            Money::from_minor(usd.clone(), 50_000),
            money_basis(
                MoneyOf::Statutory {
                    edition: "TX-2026-R1".to_string(),
                },
                t1,
            ),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-13",
        category: "money_contract_guarantee_mismatch",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: TaggedMoney::new(
            Money::from_minor(usd.clone(), 800_000),
            money_basis(
                MoneyOf::ContractPrice {
                    guarantee: GuaranteeKind::Guaranteed,
                },
                t1,
            ),
        )
        .checked_add(&TaggedMoney::new(
            Money::from_minor(usd.clone(), 800_000),
            money_basis(
                MoneyOf::ContractPrice {
                    guarantee: GuaranteeKind::NonGuaranteed,
                },
                t1,
            ),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-14",
        category: "money_wholesale_plus_cost_at_fulfilment",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: TaggedMoney::new(
            Money::from_minor(usd.clone(), 120_000),
            money_basis(MoneyOf::Wholesale, t1),
        )
        .checked_add(&TaggedMoney::new(
            Money::from_minor(usd.clone(), 120_000),
            money_basis(MoneyOf::CostAtFulfilment, t1),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-15",
        category: "duration_clock_mismatch",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: tq(
            "24",
            "h",
            QuantityKind::Duration {
                clock: ClockKind::OutOfRefrigeration,
            },
            sup_a.clone(),
        )
        .checked_add(&tq(
            "48",
            "h",
            QuantityKind::Duration {
                clock: ClockKind::Waiting,
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF101-16",
        category: "ratio_weight_death_basis_mismatch",
        expected_code: 101,
        expected_guard: "G-UNIT",
        outcome: weighted_mean_ratio(&[(
            tq(
                "0.60",
                "1",
                QuantityKind::Ratio {
                    num: Box::new(cases_atneed.clone()),
                    den: Box::new(deaths_res_v1.clone()),
                },
                sup_a.clone(),
            ),
            tq("100", "death", deaths_occ_v1.clone(), sup_a.clone()),
        )])
        .map(|_| ()),
    });

    // ------------------------------------------------------------------------
    // 102 SupportMismatch (8 planted ops)
    // ------------------------------------------------------------------------
    let sup_mmwr = SupportDescriptor {
        spatial: SpatialSupport::County("48201".to_string()),
        entity: EntitySupport::Facility("FAC-001".to_string()),
        temporal: TemporalSupport::MmwrWeek { year: 2026, week: 4 },
    };
    let sup_src_week = SupportDescriptor {
        spatial: SpatialSupport::County("48201".to_string()),
        entity: EntitySupport::Facility("FAC-001".to_string()),
        temporal: TemporalSupport::SourceWeek {
            source: "statcan".to_string(),
            label: "2026-W04".to_string(),
        },
    };
    let sup_contract_unalloc = SupportDescriptor {
        spatial: SpatialSupport::County("48201".to_string()),
        entity: EntitySupport::Facility("FAC-001".to_string()),
        temporal: TemporalSupport::ContractLife {
            contract_id: "PN-1001".to_string(),
            allocation_rule: None,
        },
    };
    let sup_contract_alloc_a = SupportDescriptor {
        spatial: SpatialSupport::County("48201".to_string()),
        entity: EntitySupport::Facility("FAC-001".to_string()),
        temporal: TemporalSupport::ContractLife {
            contract_id: "PN-1001".to_string(),
            allocation_rule: Some("pro-rata-v1".to_string()),
        },
    };
    let sup_contract_alloc_b = SupportDescriptor {
        spatial: SpatialSupport::County("48201".to_string()),
        entity: EntitySupport::Facility("FAC-001".to_string()),
        temporal: TemporalSupport::ContractLife {
            contract_id: "PN-1001".to_string(),
            allocation_rule: Some("milestone-v1".to_string()),
        },
    };
    let sup_state = SupportDescriptor {
        spatial: SpatialSupport::State("TX".to_string()),
        entity: EntitySupport::Facility("FAC-001".to_string()),
        temporal: TemporalSupport::CalendarMonth { year: 2026, month: 1 },
    };
    let sup_catchment = SupportDescriptor {
        spatial: SpatialSupport::Catchment("CATCH-HOU".to_string()),
        entity: EntitySupport::Facility("FAC-001".to_string()),
        temporal: TemporalSupport::CalendarMonth { year: 2026, month: 1 },
    };
    let sup_site = SupportDescriptor {
        spatial: SpatialSupport::Site("SITE-01".to_string()),
        entity: EntitySupport::Facility("FAC-001".to_string()),
        temporal: TemporalSupport::CalendarMonth { year: 2026, month: 1 },
    };
    let sup_case_entity = SupportDescriptor {
        spatial: SpatialSupport::County("48201".to_string()),
        entity: EntitySupport::Case("CASE-01".to_string()),
        temporal: TemporalSupport::CalendarMonth { year: 2026, month: 1 },
    };
    let sup_month_feb = support_county_month("48201", 2026, 2);

    ops.push(PlantedOp {
        case_id: "REF102-01",
        category: "mmwr_week_plus_calendar_month",
        expected_code: 102,
        expected_guard: "G-UNIT",
        outcome: tq("10", "death", deaths_res_v1.clone(), sup_mmwr.clone())
            .checked_add(&tq("40", "death", deaths_res_v1.clone(), sup_a.clone()))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF102-02",
        category: "mmwr_week_plus_statcan_source_week",
        expected_code: 102,
        expected_guard: "G-UNIT",
        outcome: tq("10", "death", deaths_res_v1.clone(), sup_mmwr)
            .checked_add(&tq("10", "death", deaths_res_v1.clone(), sup_src_week))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF102-03",
        category: "contract_life_unallocated_plus_calendar_month",
        expected_code: 102,
        expected_guard: "G-UNIT",
        outcome: tq(
            "1000",
            "USD@v0",
            QuantityKind::Money {
                basis: money_basis(MoneyOf::Collected, t1),
                unit: usd.clone(),
            },
            sup_contract_unalloc,
        )
        .checked_add(&tq(
            "100",
            "USD@v0",
            QuantityKind::Money {
                basis: money_basis(MoneyOf::Collected, t1),
                unit: usd.clone(),
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF102-04",
        category: "county_plus_state_spatial_support",
        expected_code: 102,
        expected_guard: "G-UNIT",
        outcome: tq("10", "death", deaths_res_v1.clone(), sup_a.clone())
            .checked_add(&tq("1000", "death", deaths_res_v1.clone(), sup_state))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF102-05",
        category: "site_plus_catchment_spatial_support",
        expected_code: 102,
        expected_guard: "G-UNIT",
        outcome: tq("5", "case", cases_atneed.clone(), sup_site)
            .checked_add(&tq("50", "case", cases_atneed.clone(), sup_catchment))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF102-06",
        category: "case_plus_facility_entity_support",
        expected_code: 102,
        expected_guard: "G-UNIT",
        outcome: tq("1", "case", cases_atneed.clone(), sup_case_entity)
            .checked_add(&tq("10", "case", cases_atneed.clone(), sup_a.clone()))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF102-07",
        category: "mismatched_calendar_months",
        expected_code: 102,
        expected_guard: "G-UNIT",
        outcome: tq("10", "death", deaths_res_v1.clone(), sup_a.clone())
            .checked_add(&tq("12", "death", deaths_res_v1.clone(), sup_month_feb))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF102-08",
        category: "contract_life_allocation_rule_mismatch",
        expected_code: 102,
        expected_guard: "G-UNIT",
        outcome: tq("50", "case", cases_atneed.clone(), sup_contract_alloc_a)
            .checked_add(&tq("50", "case", cases_atneed.clone(), sup_contract_alloc_b))
            .map(|_| ()),
    });

    // ------------------------------------------------------------------------
    // 103 NonAdditiveAggregate (8 planted ops)
    // ------------------------------------------------------------------------
    let ratio_kind = QuantityKind::Ratio {
        num: Box::new(cases_atneed.clone()),
        den: Box::new(deaths_res_v1.clone()),
    };
    ops.push(PlantedOp {
        case_id: "REF103-01",
        category: "sum_intensive_temperature",
        expected_code: 103,
        expected_guard: "G-UNIT",
        outcome: tq(
            "38",
            "degF",
            QuantityKind::Temperature {
                scale: TempScale::Fahrenheit,
            },
            sup_a.clone(),
        )
        .checked_add(&tq(
            "39",
            "degF",
            QuantityKind::Temperature {
                scale: TempScale::Fahrenheit,
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF103-02",
        category: "sum_ratio",
        expected_code: 103,
        expected_guard: "G-UNIT",
        outcome: tq("0.55", "1", ratio_kind.clone(), sup_a.clone())
            .checked_add(&tq("0.65", "1", ratio_kind.clone(), sup_a.clone()))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF103-03",
        category: "sum_probability",
        expected_code: 103,
        expected_guard: "G-UNIT",
        outcome: tq(
            "0.40",
            "1",
            QuantityKind::Probability {
                event: "cremation".to_string(),
            },
            sup_a.clone(),
        )
        .checked_add(&tq(
            "0.70",
            "1",
            QuantityKind::Probability {
                event: "cremation".to_string(),
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF103-04",
        category: "sum_share",
        expected_code: 103,
        expected_guard: "G-UNIT",
        outcome: tq(
            "0.25",
            "1",
            QuantityKind::Share {
                def: "market_share".to_string(),
            },
            sup_a.clone(),
        )
        .checked_add(&tq(
            "0.30",
            "1",
            QuantityKind::Share {
                def: "market_share".to_string(),
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF103-05",
        category: "sum_quantile",
        expected_code: 103,
        expected_guard: "G-UNIT",
        outcome: tq(
            "72",
            "h",
            QuantityKind::Quantile {
                p_bps: 9000,
                of: Box::new(QuantityKind::Duration {
                    clock: ClockKind::Dwell,
                }),
            },
            sup_a.clone(),
        )
        .checked_add(&tq(
            "84",
            "h",
            QuantityKind::Quantile {
                p_bps: 9000,
                of: Box::new(QuantityKind::Duration {
                    clock: ClockKind::Dwell,
                }),
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF103-06",
        category: "sum_category",
        expected_code: 103,
        expected_guard: "G-UNIT",
        outcome: tq(
            "1",
            "code",
            QuantityKind::Category {
                scheme: "icd10".to_string(),
            },
            sup_a.clone(),
        )
        .checked_add(&tq(
            "2",
            "code",
            QuantityKind::Category {
                scheme: "icd10".to_string(),
            },
            sup_a.clone(),
        ))
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF103-07",
        category: "unweighted_mean_of_ratios",
        expected_code: 103,
        expected_guard: "G-UNIT",
        outcome: TaggedQty::unweighted_mean(&[
            tq("0.40", "1", ratio_kind.clone(), sup_a.clone()),
            tq("0.80", "1", ratio_kind.clone(), sup_a.clone()),
        ])
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF103-08",
        category: "weighted_mean_ratio_zero_total_weight",
        expected_code: 103,
        expected_guard: "G-UNIT",
        outcome: weighted_mean_ratio(&[(
            tq("0.50", "1", ratio_kind, sup_a.clone()),
            tq("0", "death", deaths_res_v1, sup_a.clone()),
        )])
        .map(|_| ()),
    });

    // ------------------------------------------------------------------------
    // 104 UnregisteredConversion (6 planted ops)
    // ------------------------------------------------------------------------
    let card = ConversionCard::new(
        "CARD-CREM-LOAD-01",
        uref("lb"),
        uref("min"),
        ExactRational::new(1, 2).unwrap(),
        ExactRational::from_int(30),
        ExactRational::from_int(50),
        ExactRational::from_int(500),
    )
    .unwrap();

    ops.push(PlantedOp {
        case_id: "REF104-01",
        category: "ad_hoc_typed_factor",
        expected_code: 104,
        expected_guard: "G-UNIT",
        outcome: convert_with_ad_hoc_factor(
            &qty("10", "ft"),
            &uref("m"),
            ExactRational::new(3048, 10000).unwrap(),
        )
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF104-02",
        category: "unregistered_definitional_pair_h_to_mo",
        expected_code: 104,
        expected_guard: "G-UNIT",
        outcome: constants::convert_definitional(&qty("720", "h"), &uref("mo"), &r2).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF104-03",
        category: "conversion_card_below_valid_min",
        expected_code: 104,
        expected_guard: "G-UNIT",
        outcome: card.apply(&qty("49", "lb"), &r2).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF104-04",
        category: "conversion_card_above_valid_max",
        expected_code: 104,
        expected_guard: "G-UNIT",
        outcome: card.apply(&qty("501", "lb"), &r2).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF104-05",
        category: "conversion_card_source_unit_mismatch",
        expected_code: 104,
        expected_guard: "G-UNIT",
        outcome: card.apply(&qty("100", "kg"), &r2).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF104-06",
        category: "definitional_unknown_unit",
        expected_code: 104,
        expected_guard: "G-UNIT",
        outcome: constants::convert_definitional(&qty("1", "furlong"), &uref("m"), &r2)
            .map(|_| ()),
    });

    // ------------------------------------------------------------------------
    // 105 CurrencyWithoutFx (6 planted ops)
    // ------------------------------------------------------------------------
    let m_usd = Money::from_minor(usd.clone(), 10_000);
    let m_cad = Money::from_minor(cad.clone(), 10_000);
    let m_eur = Money::from_minor(eur.clone(), 10_000);
    let m_usd_v1 = Money::from_minor(usd.with_version(1), 10_000);

    ops.push(PlantedOp {
        case_id: "REF105-01",
        category: "usd_plus_cad",
        expected_code: 105,
        expected_guard: "G-MONEY",
        outcome: m_usd.checked_add(&m_cad).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF105-02",
        category: "cad_minus_usd",
        expected_code: 105,
        expected_guard: "G-MONEY",
        outcome: m_cad.checked_sub(&m_usd).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF105-03",
        category: "tagged_usd_plus_eur",
        expected_code: 105,
        expected_guard: "G-MONEY",
        outcome: TaggedMoney::new(m_usd.clone(), money_basis(MoneyOf::Collected, t1))
            .checked_add(&TaggedMoney::new(
                m_eur,
                money_basis(MoneyOf::Collected, t1),
            ))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF105-04",
        category: "usd_v0_plus_usd_v1",
        expected_code: 105,
        expected_guard: "G-MONEY",
        outcome: m_usd.checked_add(&m_usd_v1).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF105-05",
        category: "fx_claim_wrong_source_currency",
        expected_code: 105,
        expected_guard: "G-MONEY",
        outcome: {
            let fx_cad_eur = FxClaim::new(
                cad.clone(),
                eur,
                qty("0.68", "EUR/CAD"),
                ts(t1),
                FxKind::Spot,
                SourceDocRef::new("FX-CAD-EUR").unwrap(),
            )
            .unwrap();
            TaggedMoney::new(m_usd.clone(), money_basis(MoneyOf::Collected, t1))
                .convert_currency(&fx_cad_eur, &r2)
                .map(|_| ())
        },
    });
    ops.push(PlantedOp {
        case_id: "REF105-06",
        category: "fx_claim_non_positive_rate",
        expected_code: 105,
        expected_guard: "G-MONEY",
        outcome: FxClaim::new(
            usd.clone(),
            cad.clone(),
            qty("0.00", "CAD/USD"),
            ts(t1),
            FxKind::Spot,
            SourceDocRef::new("FX-ZERO").unwrap(),
        )
        .map(|_| ()),
    });

    // ------------------------------------------------------------------------
    // 106 MoneyBasisMismatch (12 planted ops)
    // ------------------------------------------------------------------------
    let tm_nom_pre_t1 = TaggedMoney::new(m_usd.clone(), money_basis(MoneyOf::Collected, t1));
    let tm_real_cpi_b1 = TaggedMoney::new(
        m_usd.clone(),
        MoneyBasis::new(
            MoneyOf::Collected,
            PriceLevel::Real {
                base: ts(1_735_689_600),
                deflator: "CPI-U".to_string(),
            },
            TaxBasis::PreTax,
            ts(t1),
        ),
    );
    let tm_real_cpi_b2 = TaggedMoney::new(
        m_usd.clone(),
        MoneyBasis::new(
            MoneyOf::Collected,
            PriceLevel::Real {
                base: ts(1_704_067_200),
                deflator: "CPI-U".to_string(),
            },
            TaxBasis::PreTax,
            ts(t1),
        ),
    );
    let tm_real_pce_b1 = TaggedMoney::new(
        m_usd.clone(),
        MoneyBasis::new(
            MoneyOf::Collected,
            PriceLevel::Real {
                base: ts(1_735_689_600),
                deflator: "PCE".to_string(),
            },
            TaxBasis::PreTax,
            ts(t1),
        ),
    );
    let tm_aftertax_us = TaggedMoney::new(
        m_usd.clone(),
        MoneyBasis::new(
            MoneyOf::Collected,
            PriceLevel::Nominal,
            TaxBasis::AfterTax {
                regime: "US-FED".to_string(),
            },
            ts(t1),
        ),
    );
    let tm_aftertax_ca = TaggedMoney::new(
        m_usd.clone(),
        MoneyBasis::new(
            MoneyOf::Collected,
            PriceLevel::Nominal,
            TaxBasis::AfterTax {
                regime: "CA-FED".to_string(),
            },
            ts(t1),
        ),
    );
    let tm_trust_cost = TaggedMoney::new(
        m_usd.clone(),
        money_basis(MoneyOf::TrustCarrying(TrustCarryingKind::Cost), t1),
    );
    let tm_trust_fv = TaggedMoney::new(
        m_usd.clone(),
        money_basis(MoneyOf::TrustCarrying(TrustCarryingKind::FairValue), t1),
    );
    let tm_nom_pre_t2 = TaggedMoney::new(m_usd.clone(), money_basis(MoneyOf::Collected, t2));

    ops.push(PlantedOp {
        case_id: "REF106-01",
        category: "nominal_plus_real",
        expected_code: 106,
        expected_guard: "G-MONEY",
        outcome: tm_nom_pre_t1.checked_add(&tm_real_cpi_b1).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF106-02",
        category: "real_base_year_mismatch",
        expected_code: 106,
        expected_guard: "G-MONEY",
        outcome: tm_real_cpi_b1.checked_add(&tm_real_cpi_b2).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF106-03",
        category: "real_deflator_mismatch",
        expected_code: 106,
        expected_guard: "G-MONEY",
        outcome: tm_real_cpi_b1.checked_add(&tm_real_pce_b1).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF106-04",
        category: "pretax_plus_aftertax",
        expected_code: 106,
        expected_guard: "G-MONEY",
        outcome: tm_nom_pre_t1.checked_add(&tm_aftertax_us).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF106-05",
        category: "aftertax_regime_mismatch",
        expected_code: 106,
        expected_guard: "G-MONEY",
        outcome: tm_aftertax_us.checked_add(&tm_aftertax_ca).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF106-06",
        category: "trust_carrying_cost_plus_fair_value",
        expected_code: 106,
        expected_guard: "G-MONEY",
        outcome: tm_trust_cost.checked_add(&tm_trust_fv).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF106-07",
        category: "money_as_of_mismatch",
        expected_code: 106,
        expected_guard: "G-MONEY",
        outcome: tm_nom_pre_t1.checked_add(&tm_nom_pre_t2).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF106-08",
        category: "rate_real_on_nominal_flow",
        expected_code: 106,
        expected_guard: "G-MONEY",
        outcome: RateClaim::new(
            qty("0.03", "1/yr"),
            PriceLevel::Real {
                base: ts(1_735_689_600),
                deflator: "CPI-U".to_string(),
            },
            TaxBasis::PreTax,
            Compounding::Simple,
            DayCount::Act365Fixed,
            ts(t1),
            RateSource::Registered {
                source_id: "FRED".to_string(),
                series: "DFII5".to_string(),
            },
        )
        .apply_to_flow(&tm_nom_pre_t1, ExactRational::from_int(1), &r2)
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF106-09",
        category: "rate_aftertax_on_pretax_flow",
        expected_code: 106,
        expected_guard: "G-MONEY",
        outcome: RateClaim::new(
            qty("0.04", "1/yr"),
            PriceLevel::Nominal,
            TaxBasis::AfterTax {
                regime: "US-FED".to_string(),
            },
            Compounding::Simple,
            DayCount::Act365Fixed,
            ts(t1),
            RateSource::Contractual {
                contract_ref: "TRUST-01".to_string(),
            },
        )
        .apply_to_flow(&tm_nom_pre_t1, ExactRational::from_int(1), &r2)
        .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF106-10",
        category: "fx_date_mismatch_vs_flow_as_of",
        expected_code: 106,
        expected_guard: "G-MONEY",
        outcome: {
            let fx = FxClaim::new(
                usd.clone(),
                cad,
                qty("1.35", "CAD/USD"),
                ts(t2),
                FxKind::NoonFixing,
                SourceDocRef::new("BOC-FX-T2").unwrap(),
            )
            .unwrap();
            tm_nom_pre_t1.convert_currency(&fx, &r2).map(|_| ())
        },
    });
    ops.push(PlantedOp {
        case_id: "REF106-11",
        category: "positive_money_try_new_zero",
        expected_code: 106,
        expected_guard: "G-MONEY",
        outcome: PositiveMoney::try_new(Money::zero(usd.clone())).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF106-12",
        category: "positive_money_try_new_negative",
        expected_code: 106,
        expected_guard: "G-MONEY",
        outcome: PositiveMoney::try_new(Money::from_minor(usd.clone(), -1)).map(|_| ()),
    });

    // ------------------------------------------------------------------------
    // 107 UndeclaredRounding (10 planted ops)
    // ------------------------------------------------------------------------
    ops.push(PlantedOp {
        case_id: "REF107-01",
        category: "money_from_f64_without_rounding",
        expected_code: 107,
        expected_guard: "G-MONEY",
        outcome: Money::from_f64_without_rounding(19.99, &usd).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF107-02",
        category: "exact_qty_from_f64_without_rounding",
        expected_code: 107,
        expected_guard: "G-MONEY",
        outcome: ExactQty::from_f64_without_rounding(39.5, uref("degF")).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF107-03",
        category: "money_parse_excess_fractional_digits",
        expected_code: 107,
        expected_guard: "G-MONEY",
        outcome: Money::parse_decimal("99.995", usd.clone()).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF107-04",
        category: "exact_qty_rescale_down_without_rounding",
        expected_code: 107,
        expected_guard: "G-MONEY",
        outcome: qty("12.345", "USD@v0").rescale_up(2).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF107-05",
        category: "invalid_fa_rounding_law_id_0",
        expected_code: 107,
        expected_guard: "G-MONEY",
        outcome: RoundingRule::from_fa_law_id(0).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF107-06",
        category: "invalid_fa_rounding_law_id_10",
        expected_code: 107,
        expected_guard: "G-MONEY",
        outcome: RoundingRule::from_fa_law_id(10).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF107-07",
        category: "money_from_nan_with_rounding",
        expected_code: 107,
        expected_guard: "G-MONEY",
        outcome: Money::from_f64_with_rounding(f64::NAN, usd.clone(), &r2).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF107-08",
        category: "money_from_inf_with_rounding",
        expected_code: 107,
        expected_guard: "G-MONEY",
        outcome: Money::from_f64_with_rounding(f64::INFINITY, usd.clone(), &r2).map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF107-09",
        category: "money_i128_overflow",
        expected_code: 107,
        expected_guard: "G-MONEY",
        outcome: Money::from_minor(usd.clone(), i128::MAX)
            .checked_add(&Money::from_minor(usd.clone(), 1))
            .map(|_| ()),
    });
    ops.push(PlantedOp {
        case_id: "REF107-10",
        category: "money_rounding_scale_mismatch",
        expected_code: 107,
        expected_guard: "G-MONEY",
        outcome: Money::from_f64_with_rounding(10.0, usd, &r3).map(|_| ()),
    });

    ops
}

#[test]
fn gate_unit_01_planted_refusals_table_and_jsonl_log() {
    let ops = build_planted_operations();
    assert!(
        ops.len() >= 50,
        "GATE-UNIT-01 requires >= 50 planted operations, got {}",
        ops.len()
    );

    let log_path = units_refuse_log_path();
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).expect("create target/test-logs directory");
    }
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&log_path)
        .expect("open target/test-logs/units-refuse.jsonl");

    let mut passed = 0_usize;
    let total = ops.len();

    for op in &ops {
        match &op.outcome {
            Err(refusal) => {
                let observed = refusal.code();
                let exit = refusal.exit_code();
                let guard = refusal.guard();
                let fix = refusal.fix();
                let ok = observed == op.expected_code
                    && exit == 3
                    && guard == op.expected_guard
                    && !fix.trim().is_empty();
                let status = if ok { "pass" } else { "fail" };

                let _ = writeln!(
                    file,
                    "{{\"bead\":\"fdc-program-upi.1.26\",\"gate\":\"GATE-UNIT-01\",\"case_id\":\"{}\",\"category\":\"{}\",\"expected_code\":{},\"observed_code\":{},\"exit_code\":{},\"guard\":\"{}\",\"fix\":\"{}\",\"status\":\"{}\"}}",
                    json_escape(op.case_id),
                    json_escape(op.category),
                    op.expected_code,
                    observed,
                    exit,
                    json_escape(guard),
                    json_escape(&fix),
                    status
                );

                assert_eq!(
                    observed,
                    op.expected_code,
                    "case {} ({}) refused with wrong code (log: {})",
                    op.case_id,
                    op.category,
                    log_path.display()
                );
                assert_eq!(
                    exit,
                    3,
                    "case {} ({}) had wrong exit code (log: {})",
                    op.case_id,
                    op.category,
                    log_path.display()
                );
                assert_eq!(
                    guard,
                    op.expected_guard,
                    "case {} ({}) had wrong guard (log: {})",
                    op.case_id,
                    op.category,
                    log_path.display()
                );
                assert!(
                    !fix.trim().is_empty(),
                    "case {} ({}) had empty fix text (log: {})",
                    op.case_id,
                    op.category,
                    log_path.display()
                );
                passed += 1;
            }
            Ok(()) => {
                let _ = writeln!(
                    file,
                    "{{\"bead\":\"fdc-program-upi.1.26\",\"gate\":\"GATE-UNIT-01\",\"case_id\":\"{}\",\"category\":\"{}\",\"expected_code\":{},\"observed_code\":null,\"exit_code\":0,\"guard\":null,\"fix\":\"\",\"status\":\"fail\"}}",
                    json_escape(op.case_id),
                    json_escape(op.category),
                    op.expected_code
                );
                panic!(
                    "planted invalid op {} ({}) unexpectedly succeeded instead of refusing {} (log: {})",
                    op.case_id,
                    op.category,
                    op.expected_code,
                    log_path.display()
                );
            }
        }
    }

    let _ = writeln!(
        file,
        "{{\"bead\":\"fdc-program-upi.1.26\",\"gate\":\"GATE-UNIT-01\",\"summary\":true,\"total\":{total},\"passed\":{passed},\"refusal_rate_pct\":100.0}}"
    );
    assert_eq!(passed, total);
}

#[test]
fn gate_unit_01_constants_roundtrip_and_temperature_straddle() {
    let r6 = Rounding::new(RoundingRule::HalfEven, 6, "gate.roundtrip").unwrap();

    // ft -> m -> ft round-trip within 1 ULP at declared scale 6
    let ft_in = qty("123.456789", "ft");
    let (m_mid, _) = constants::convert_definitional(&ft_in, &uref("m"), &r6).unwrap();
    let (ft_out, _) = constants::convert_definitional(&m_mid, &uref("ft"), &r6).unwrap();
    assert!((ft_in.mantissa() - ft_out.mantissa()).abs() <= 1);

    // lb -> kg -> lb round-trip within 1 ULP at declared scale 6
    let lb_in = qty("215.500000", "lb");
    let (kg_mid, _) = constants::convert_definitional(&lb_in, &uref("kg"), &r6).unwrap();
    let (lb_out, _) = constants::convert_definitional(&kg_mid, &uref("lb"), &r6).unwrap();
    assert!((lb_in.mantissa() - lb_out.mantissa()).abs() <= 1);

    // degF -> degC -> K -> degF round-trip within 1 ULP at declared scale 6
    let f_in = qty("40.000000", "degF");
    let (c_mid, _) = constants::convert_definitional(&f_in, &uref("degC"), &r6).unwrap();
    let (k_mid, _) = constants::convert_definitional(&c_mid, &uref("K"), &r6).unwrap();
    let (f_out, _) = constants::convert_definitional(&k_mid, &uref("degF"), &r6).unwrap();
    assert!((f_in.mantissa() - f_out.mantissa()).abs() <= 1);

    // GATE-UNIT-01 canonical temperature fixture: [4.35, 4.45) °C vs <= 40 °F -> BoundStraddled
    let reading_44 = TemperatureReading::from_displayed_celsius_tenths(44).unwrap();
    let bound_40f = ExactRational::from_int(40);
    let eval = reading_44
        .evaluate_max_bound(bound_40f, TempScale::Fahrenheit)
        .unwrap();
    assert_eq!(
        eval,
        BoundEval::Indeterminate(BoundIndeterminate::BoundStraddled {
            bound: ExactRational::from_int(40),
            interval_lo: ExactRational::new(3983, 100).unwrap(),
            interval_hi: ExactRational::new(4001, 100).unwrap(),
        })
    );

    // Strictly compliant (4.3 °C -> [39.65, 39.83) °F) and strictly violated (4.5 °C -> [40.01, 40.19) °F)
    let reading_43 = TemperatureReading::from_displayed_celsius_tenths(43).unwrap();
    assert_eq!(
        reading_43
            .evaluate_max_bound(bound_40f, TempScale::Fahrenheit)
            .unwrap(),
        BoundEval::Satisfied
    );
    let reading_45 = TemperatureReading::from_displayed_celsius_tenths(45).unwrap();
    assert_eq!(
        reading_45
            .evaluate_max_bound(bound_40f, TempScale::Fahrenheit)
            .unwrap(),
        BoundEval::Violated
    );

    // Intervals round outward: Floor on lo, Ceiling on hi.
    let iv = ExactInterval::half_open(
        ExactRational::new(3983, 100).unwrap(),
        ExactRational::new(4001, 100).unwrap(),
    )
    .unwrap();
    let (lo_q, hi_q) = iv.round_outward(1, uref("degF"), "gate.outward").unwrap();
    assert_eq!(lo_q.to_decimal_string(), "39.8");
    assert_eq!(hi_q.to_decimal_string(), "40.1");
}

#[test]
fn gate_unit_01_all_nine_fa_rounding_laws_both_signs() {
    // Halfway inputs ±0.5, ±1.5, ±2.5, ±3.5 across all 9 FA law IDs (1..=9).
    let nums: [i128; 8] = [5, -5, 15, -15, 25, -25, 35, -35];
    let table: [(u8, [i128; 8]); 9] = [
        (1, [1, 0, 2, -1, 3, -2, 4, -3]),   // HalfUp
        (2, [0, -1, 1, -2, 2, -3, 3, -4]),  // HalfDown
        (3, [0, 0, 2, -2, 2, -2, 4, -4]),   // HalfEven
        (4, [1, -1, 2, -2, 3, -3, 4, -4]),  // HalfAwayFromZero
        (5, [0, 0, 1, -1, 2, -2, 3, -3]),   // HalfTowardZero
        (6, [1, 0, 2, -1, 3, -2, 4, -3]),   // Ceiling
        (7, [0, -1, 1, -2, 2, -3, 3, -4]),  // Floor
        (8, [0, 0, 1, -1, 2, -2, 3, -3]),   // TowardZero
        (9, [1, -1, 2, -2, 3, -3, 4, -4]),  // AwayFromZero
    ];

    for (law_id, expected) in table {
        let rule = RoundingRule::from_fa_law_id(law_id).unwrap();
        for (i, &n) in nums.iter().enumerate() {
            assert_eq!(round_rational_i128(n, 10, rule).unwrap(), expected[i]);
            for scale in 0_u8..=4 {
                let r = Rounding::from_fa_law_id(law_id, scale, "gate.fa_laws").unwrap();
                let q = ExactQty::new(n, scale + 1, uref("USD@v0")).unwrap();
                let (rounded, _) = q.rescale_with_rounding(&r).unwrap();
                assert_eq!(
                    rounded.mantissa(),
                    expected[i],
                    "FA law {law_id} scale={scale} n={n}"
                );
            }
        }
    }
}

/// Deterministic SplitMix64 PRNG for std-only metamorphic testing (zero external deps).
struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[test]
fn gate_unit_01_split_merge_metamorphic_count_death_money() {
    let mut rng = SplitMix64::new(0xBD25_0001_CAFE_BABE);
    let sup = support_county_month("48201", 2026, 1);
    let t1 = 1_767_225_600_i64;
    let usd = FaUnitRef::usd();

    let weight_kinds: [(&str, QuantityKind); 3] = [
        ("slot", QuantityKind::Count { of: CountOf::Slots }),
        (
            "death",
            QuantityKind::Deaths {
                basis: DeathBasis::Residence,
                vintage: DataVintage::new("wonder-2026-01").unwrap(),
                pop: None,
            },
        ),
        (
            "USD@v0",
            QuantityKind::Money {
                basis: money_basis(MoneyOf::Collected, t1),
                unit: usd,
            },
        ),
    ];

    let num_kind = QuantityKind::Count { of: CountOf::Cases };

    for (weight_unit, weight_kind) in weight_kinds {
        let ratio_kind = QuantityKind::Ratio {
            num: Box::new(num_kind.clone()),
            den: Box::new(weight_kind.clone()),
        };

        for _trial in 0..200 {
            let n = (rng.next_u64() % 7 + 2) as usize;
            let mut pairs: Vec<(TaggedQty, TaggedQty)> = Vec::with_capacity(n);
            for _ in 0..n {
                let r_mant = ((rng.next_u64() % 10_000) as i128) - 2_000; // [-20.00, 79.99]
                let w_mant = ((rng.next_u64() % 5_000) as i128) + 1; // strictly positive
                let r_qty = ExactQty::new(r_mant, 2, uref("1")).unwrap();
                let w_qty = ExactQty::new(w_mant, 0, uref(weight_unit)).unwrap();
                pairs.push((
                    TaggedQty {
                        value: r_qty,
                        kind: ratio_kind.clone(),
                        support: sup.clone(),
                    },
                    TaggedQty {
                        value: w_qty,
                        kind: weight_kind.clone(),
                        support: sup.clone(),
                    },
                ));
            }

            let (whole_mean, whole_weight) = weighted_mean_ratio(&pairs).unwrap();

            // Split at a random cut, compute subgroup weighted means, then merge them.
            let split = (rng.next_u64() as usize % (n - 1)) + 1;
            let (left_mean, left_w) = weighted_mean_ratio(&pairs[..split]).unwrap();
            let (right_mean, right_w) = weighted_mean_ratio(&pairs[split..]).unwrap();

            let merged_weight = left_w.checked_add(right_w).unwrap();
            let merged_num = left_mean
                .checked_mul(left_w)
                .unwrap()
                .checked_add(right_mean.checked_mul(right_w).unwrap())
                .unwrap();
            let merged_mean = merged_num.checked_div(merged_weight).unwrap();

            assert_eq!(merged_weight, whole_weight);
            assert_eq!(merged_mean, whole_mean);
        }
    }
}

#[test]
fn gate_unit_01_positive_money_and_i128_overflow_refuse() {
    let usd = FaUnitRef::usd();
    assert!(PositiveMoney::new(Money::from_minor(usd.clone(), 0)).is_none());
    assert!(PositiveMoney::new(Money::from_minor(usd.clone(), -1)).is_none());
    assert!(PositiveMoney::new(Money::from_minor(usd.clone(), i128::MIN)).is_none());
    assert!(PositiveMoney::new(Money::from_minor(usd.clone(), 1)).is_some());

    let max_usd = Money::from_minor(usd.clone(), i128::MAX);
    let one_cent = Money::from_minor(usd.clone(), 1);
    assert_eq!(max_usd.checked_add(&one_cent).unwrap_err().code(), 107);
    assert_eq!(
        Money::from_f64_without_rounding(42.0, &usd)
            .unwrap_err()
            .code(),
        107
    );
}
