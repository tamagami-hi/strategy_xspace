use super::*;
use crate::results::fills::{DecisionPrices, FillReason};
use crate::results::support::fill;

fn bought_at(price: i64, decision: DecisionPrices) -> Fill {
    Fill {
        side: Side::Buy,
        opens: false,
        fill_price: price,
        decision,
        reason: FillReason::TimeExit,
        ..fill(2)
    }
}

const BOOK: DecisionPrices = DecisionPrices {
    ltp: Some(10_170),
    bid: Some(10_150),
    ask: Some(10_190),
};

fn parts(spread: Option<i64>, delay: Option<i64>) -> FillParts {
    FillParts { spread, delay }
}

#[test]
fn a_sale_pays_its_seen_price_over_the_bid_and_then_what_the_bid_fell() {
    let sold = fill(1);
    assert_eq!(
        (sold.side, sold.fill_price, sold.spread_slippage),
        (Side::Sell, 10_140, Some(1_950))
    );
    assert_eq!(decision_touch(&sold), Some(10_150));
    assert_eq!(fill_parts(&sold), parts(Some(1_300), Some(650)));
}

#[test]
fn a_buy_pays_the_ask_over_its_seen_price_and_then_what_the_ask_rose() {
    let bought = bought_at(10_220, BOOK);
    assert_eq!(decision_touch(&bought), Some(10_190));
    assert_eq!(fill_parts(&bought), parts(Some(1_300), Some(1_950)));
}

#[test]
fn a_fill_at_its_seen_price_gets_its_spread_back_as_a_negative_delay() {
    assert_eq!(
        fill_parts(&bought_at(10_170, BOOK)),
        parts(Some(1_300), Some(-1_300))
    );
}

#[test]
fn a_part_whose_touch_is_unknown_stays_unknown() {
    let no_ask = DecisionPrices { ask: None, ..BOOK };
    assert_eq!(fill_parts(&bought_at(10_220, no_ask)), parts(None, None));
    let no_bid = Fill {
        decision: DecisionPrices { bid: None, ..BOOK },
        ..fill(1)
    };
    assert_eq!(fill_parts(&no_bid), parts(None, None));
    let unseen = DecisionPrices { ltp: None, ..BOOK };
    assert_eq!(
        fill_parts(&bought_at(10_220, unseen)),
        parts(None, Some(1_950))
    );
    let sold_without_ask = Fill {
        decision: DecisionPrices { ask: None, ..BOOK },
        ..fill(1)
    };
    assert_eq!(fill_parts(&sold_without_ask), parts(Some(1_300), Some(650)));
}

#[test]
fn a_settlement_traded_nothing_so_both_its_parts_are_zero() {
    let settled = Fill {
        side: Side::Buy,
        opens: false,
        fill_price: 0,
        decision: DecisionPrices {
            ltp: None,
            bid: None,
            ask: None,
        },
        spread_slippage: Some(0),
        reason: FillReason::Expiry,
        ..fill(3)
    };
    assert_eq!(fill_parts(&settled), parts(Some(0), Some(0)));
}

#[test]
fn a_sum_with_an_unknown_part_is_unknown_and_each_part_keeps_its_own_count() {
    let known = fill(1);
    let unseen = bought_at(10_220, DecisionPrices { ltp: None, ..BOOK });
    let split = summed(&[&known, &unseen]);
    assert_eq!(split, parts(None, Some(2_600)));
    assert_eq!(touchless_label(&[&known, &unseen]), None);
    let touchless = bought_at(10_220, DecisionPrices { ask: None, ..BOOK });
    assert_eq!(
        touchless_label(&[&known, &touchless]).as_deref(),
        Some("1 fill with no touch at its decision second, so its spread and delay are unknown")
    );
    assert_eq!(
        touchless_label(&[&touchless, &touchless]).as_deref(),
        Some(
            "2 fills with no touch at their decision second, so their spread and delay are unknown"
        )
    );
}
