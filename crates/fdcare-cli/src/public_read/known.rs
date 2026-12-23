//! `KAT-DC-19`: what SCI published for FY2025, as eight identities with their amounts (plan §32.3).
//!
//! The amounts are the known answers, kept apart from any mirror. A mirror passes when its own cells
//! add up to them. Cells are named the way the reviewed recipe of the annual report names them.

use fdcare_core::rights::issuer_mirror::Unit;

/// SCI's central index key.
pub(super) const SCI: u32 = 89_089;
/// The balance date of the annual report.
pub(super) const YEAR_END: &str = "2025-12-31";

/// One published total, and the signed cells that make it up.
pub(super) struct Sum {
    pub total: &'static str,
    pub amount: &'static str,
    pub unit: Unit,
    pub terms: &'static [(&'static str, i8)],
}

pub(super) struct Known {
    pub id: &'static str,
    pub sums: &'static [Sum],
}

const fn thousands(
    total: &'static str,
    amount: &'static str,
    terms: &'static [(&'static str, i8)],
) -> Sum {
    Sum {
        total,
        amount,
        unit: Unit::UsdThousands,
        terms,
    }
}

const fn billions(
    total: &'static str,
    amount: &'static str,
    terms: &'static [(&'static str, i8)],
) -> Sum {
    Sum {
        total,
        amount,
        unit: Unit::UsdBillions,
        terms,
    }
}

pub(super) const EIGHT: [Known; 8] = [
    Known {
        id: "roll-forward",
        sums: &[
            thousands(
                "closing",
                "7563664",
                &[
                    ("opening", 1),
                    ("sales", 1),
                    ("income", 1),
                    ("acquired", 1),
                    ("services", -1),
                    ("contracts", -1),
                    ("refunds", -1),
                    ("fx", 1),
                    ("other", 1),
                ],
            ),
            thousands(
                "closing",
                "7563664",
                &[("deferred-net", 1), ("held-in-trust", 1)],
            ),
        ],
    },
    Known {
        id: "trust-investments",
        sums: &[
            thousands(
                "trust-gross",
                "8197570",
                &[("trust-fair", 1), ("trust-other", 1)],
            ),
            thousands(
                "trust-net",
                "5798957",
                &[("trust-gross", 1), ("trust-care", -1)],
            ),
            thousands(
                "trust-total",
                "7360793",
                &[("trust-net", 1), ("trust-receivable", 1)],
            ),
        ],
    },
    Known {
        id: "fair-value",
        sums: &[thousands(
            "fair-value",
            "7965010",
            &[("fair-cost", 1), ("fair-gains", 1), ("fair-losses", -1)],
        )],
    },
    Known {
        id: "deferred-revenue",
        sums: &[thousands(
            "revenue-net",
            "1779266",
            &[("revenue-gross", 1), ("revenue-cancelable", -1)],
        )],
    },
    Known {
        id: "funeral-revenue",
        sums: &[
            thousands(
                "funeral-core",
                "1978721",
                &[("funeral-atneed", 1), ("funeral-preneed", 1)],
            ),
            thousands(
                "funeral-total",
                "2405530",
                &[
                    ("funeral-core", 1),
                    ("funeral-other-1", 1),
                    ("funeral-other-2", 1),
                    ("funeral-other-3", 1),
                ],
            ),
        ],
    },
    Known {
        id: "cemetery-revenue",
        sums: &[
            thousands(
                "cemetery-core",
                "1753544",
                &[
                    ("cemetery-part-1", 1),
                    ("cemetery-part-2", 1),
                    ("cemetery-part-3", 1),
                ],
            ),
            thousands(
                "cemetery-total",
                "1903704",
                &[("cemetery-core", 1), ("cemetery-other", 1)],
            ),
        ],
    },
    Known {
        id: "total-revenue",
        sums: &[
            thousands(
                "total-revenue",
                "4309234",
                &[("funeral-total", 1), ("cemetery-total", 1)],
            ),
            thousands(
                "total-revenue",
                "4309234",
                &[("total-us", 1), ("total-canada", 1)],
            ),
        ],
    },
    Known {
        id: "backlog",
        sums: &[
            billions(
                "backlog-trust",
                "8.28",
                &[
                    ("backlog-deferred", 1),
                    ("backlog-cancelable", 1),
                    ("backlog-receipts", 1),
                    ("backlog-allowance", -1),
                ],
            ),
            billions(
                "backlog-total",
                "17.01",
                &[("backlog-trust", 1), ("backlog-insurance", 1)],
            ),
        ],
    },
];

/// Two gaps the published figures leave open. They are carried as `conflicted` and never closed.
pub(super) const GAPS: [(&str, &str); 2] = [("care-gap", "17106"), ("preneed-gap", "14559")];

/// `KAT-DC-33`: comparable services as SCI gave them, by base year and calendar year. The 2024 figure
/// was restated when the base moved, so the two bases never make one series.
pub(super) const MEASURE: &str = "comparable-services";
pub(super) const SUPPORT: &str = "consolidated";
pub(super) const COMPARABLE: [(i16, &str, &str); 3] = [
    (2024, "2024-01-01/2024-12-31", "347894"),
    (2025, "2024-01-01/2024-12-31", "350607"),
    (2025, "2025-01-01/2025-12-31", "347696"),
];
