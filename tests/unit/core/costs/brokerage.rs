use super::*;
use crate::costs::freeze::{Freezes, Slicing};
use crate::costs::support::{NANO, plans};
use time::macros::date;

fn plan_row(per_order: Option<i64>, pct: Option<i64>, cap: Option<i64>) -> BrokeragePlanRow {
    BrokeragePlanRow {
        id: 1,
        name: "p".to_string(),
        instrument_kind: InstrumentKind::IndexFuture,
        per_order_paise: per_order,
        pct_ppb: pct,
        cap_paise: cap,
        effective_from: date!(2024 - 01 - 01),
        verified: false,
    }
}

const TURNOVER: i128 = 162_500_000 * NANO;
const PRICE: i128 = 2_500_000 * NANO;
const QUANTITY: i64 = 65;

#[test]
fn brokerage_takes_simulator_6_s_four_cases() {
    let paise = |value: Option<i128>| value.map(|e18| e18 / (NANO * NANO));
    assert_eq!(
        paise(per_order(&plan_row(Some(2_000), None, None), TURNOVER)),
        Some(2_000)
    );
    assert_eq!(
        paise(per_order(&plan_row(None, Some(300_000), None), TURNOVER)),
        Some(48_750)
    );
    assert_eq!(
        paise(per_order(
            &plan_row(None, Some(300_000), Some(2_000)),
            TURNOVER
        )),
        Some(2_000)
    );
    assert_eq!(
        paise(per_order(
            &plan_row(Some(2_000), Some(300_000), None),
            TURNOVER
        )),
        Some(2_000)
    );
    let small = 100_000 * NANO;
    assert_eq!(
        paise(per_order(
            &plan_row(Some(2_000), Some(300_000), None),
            small
        )),
        Some(30)
    );
    assert_eq!(
        per_order(&plan_row(None, None, Some(2_000)), TURNOVER),
        None
    );
}

#[test]
fn no_plan_books_none_and_a_plan_with_no_row_in_force_is_unknown() {
    let on = date!(2026 - 10 - 29);
    assert_eq!(
        brokerage(None, InstrumentKind::IndexOption, on, PRICE, QUANTITY),
        Brokerage::None
    );
    let plan = Plan {
        name: "flat 20",
        rows: plans(),
        freezes: Freezes::NONE,
    };
    assert_eq!(
        brokerage(Some(plan), InstrumentKind::IndexOption, on, PRICE, QUANTITY),
        Brokerage::Charged {
            e18: 2_000 * NANO * NANO,
            row: 7,
            verified: true,
            slicing: Some(Slicing::UNKNOWN),
        }
    );
    assert_eq!(
        brokerage(Some(plan), InstrumentKind::StockFuture, on, PRICE, QUANTITY),
        Brokerage::Unknown
    );
    let early = date!(2023 - 12 - 31);
    assert_eq!(
        brokerage(
            Some(plan),
            InstrumentKind::IndexOption,
            early,
            PRICE,
            QUANTITY
        ),
        Brokerage::Unknown
    );
}

#[test]
fn a_capped_percentage_is_charged_on_each_slice_s_own_turnover() {
    let rows = [BrokeragePlanRow {
        instrument_kind: InstrumentKind::IndexOption,
        ..plan_row(None, Some(300_000), Some(2_000))
    }];
    let freezes = crate::costs::support::freezes();
    let plan = Plan {
        name: "p",
        rows: &rows,
        freezes: Freezes {
            underlying: "NIFTY",
            rows: freezes,
        },
    };
    let on = date!(2026 - 10 - 01);
    let price = 10_000 * NANO;
    let Brokerage::Charged { e18, slicing, .. } =
        brokerage(Some(plan), InstrumentKind::IndexOption, on, price, 1_950)
    else {
        panic!("a plan row is in force");
    };
    assert_eq!(slicing.map(|slicing| slicing.orders), Some(2));
    assert_eq!(e18, 2_450 * NANO * NANO);
}

#[test]
fn a_cash_leg_is_one_order_whatever_its_quantity_and_names_no_freeze() {
    let on = date!(2026 - 10 - 29);
    let nifty = crate::costs::support::freezes();
    for kind in [
        InstrumentKind::Equity,
        InstrumentKind::EquityIntraday,
        InstrumentKind::EquityDelivery,
    ] {
        let rows = [BrokeragePlanRow {
            instrument_kind: kind,
            ..plan_row(Some(2_000), None, None)
        }];
        let plan = Plan {
            name: "p",
            rows: &rows,
            freezes: Freezes {
                underlying: "NIFTY",
                rows: nifty,
            },
        };
        assert_eq!(
            brokerage(Some(plan), kind, on, PRICE, 50_000),
            Brokerage::Charged {
                e18: 2_000 * NANO * NANO,
                row: 1,
                verified: false,
                slicing: None,
            },
            "{kind:?}"
        );
    }
}
