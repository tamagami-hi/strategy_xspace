use super::*;
use crate::costs::lots::Lot;
use crate::results::fills::FillReason;
use crate::sim::support::{CE, OPEN, context, order};

fn pending() -> Pending {
    Pending {
        order: order(CE, 0, Side::Sell, FillReason::Entry),
        decided: OPEN,
        decision: crate::results::fills::DecisionPrices {
            ltp: Some(10_170),
            bid: Some(10_150),
            ask: Some(10_190),
        },
        opens: true,
        priced: None,
        intent: crate::sim::intent::Intent::Market,
        triggered: None,
    }
}

#[test]
fn a_position_s_p_and_l_carries_its_direction() {
    let (fill, _) = fill_row(
        &context(),
        &pending(),
        Filled {
            second: OPEN + 1,
            price: 10_140,
            displayed: Some(1_800),
            at_decision_touch: false,
            unfilled_at_close: false,
        },
        1,
    );
    let short = Position {
        leg: 0,
        instrument: CE,
        side: Side::Sell,
        lots: 1,
        lot: Lot {
            size: 65,
            verified: false,
            row: 2,
        },
        quantity: 65,
        entry: fill,
        re_entry_count: 0,
        vix_entry: None,
        last_ltp: None,
        mae: 0,
        mfe: 0,
    };
    assert_eq!(short.direction(), -1);
    assert_eq!(short.pnl_at(10_000), Some(9_100));
    let long = Position {
        side: Side::Buy,
        ..short.clone()
    };
    assert_eq!(long.pnl_at(10_000), Some(-9_100));
    let open = trade_row("NIFTY", &short, None, FillReason::TimeExit, 4);
    assert_eq!(
        (open.exit_ts, open.net_pnl, open.charges),
        (None, None, None)
    );
    assert_eq!(open.trade_id, 4);
}

#[test]
fn an_unfilled_exit_s_row_carries_no_charge_and_a_filled_one_its_charges() {
    let mut exit = pending();
    exit.opens = false;
    let unfilled = Filled {
        second: OPEN + 9,
        price: 11_900,
        displayed: None,
        at_decision_touch: false,
        unfilled_at_close: true,
    };
    let (row, charged) = fill_row(&context(), &exit, unfilled, 2);
    assert!(charged.is_none());
    assert_eq!(row.charges.total(), None);
    assert_eq!(row.fill_delay_seconds, 8);
    assert_eq!(row.displayed_qty, None);
    let (row, charged) = fill_row(
        &context(),
        &exit,
        Filled {
            unfilled_at_close: false,
            ..unfilled
        },
        3,
    );
    assert_eq!(row.charges, charged.unwrap().components);
    assert!(row.charges.total().is_some());
}
