use super::*;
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
        brokerage(None, InstrumentKind::IndexOption, on, TURNOVER),
        Brokerage::None
    );
    let plan = Plan {
        name: "flat 20",
        rows: plans(),
    };
    assert_eq!(
        brokerage(Some(plan), InstrumentKind::IndexOption, on, TURNOVER),
        Brokerage::Charged {
            e18: 2_000 * NANO * NANO,
            row: 7,
            verified: true,
        }
    );
    assert_eq!(
        brokerage(Some(plan), InstrumentKind::StockFuture, on, TURNOVER),
        Brokerage::Unknown
    );
    let early = date!(2023 - 12 - 31);
    assert_eq!(
        brokerage(Some(plan), InstrumentKind::IndexOption, early, TURNOVER),
        Brokerage::Unknown
    );
}
