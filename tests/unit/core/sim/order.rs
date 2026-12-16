use super::*;
use crate::sim::quote::Quotes;
use crate::sim::support::{OPEN, Script, ce, order};

#[test]
fn slippage_is_against_the_trader_from_the_decision_ltp_and_unknown_without_it() {
    assert_eq!(
        spread_slippage(Side::Sell, 10_140, Some(10_170), 65),
        Some(1_950)
    );
    assert_eq!(
        spread_slippage(Side::Buy, 12_710, Some(12_680), 65),
        Some(1_950)
    );
    assert_eq!(
        spread_slippage(Side::Buy, 12_600, Some(12_680), 65),
        Some(-5_200)
    );
    assert_eq!(spread_slippage(Side::Sell, 10_140, None, 65), None);
}

#[test]
fn the_decision_keeps_its_second_s_ltp_bid_and_ask_and_its_touch() {
    let mut script = Script::default();
    script.quote(ce(), OPEN, 10_170, 10_150, 0);
    script.at_now(OPEN);
    let decision = decision_prices(script.at(&ce(), OPEN));
    assert_eq!(
        decision,
        DecisionPrices {
            ltp: Some(10_170),
            bid: Some(10_150),
            ask: None,
        }
    );
    let mut pending = Pending {
        order: order(ce(), 0, Side::Sell, FillReason::Entry),
        decided: OPEN,
        decision,
        opens: true,
        priced: None,
        intent: crate::sim::intent::Intent::Market,
        triggered: None,
        seen_waits: false,
        last_touch: None,
        due: None,
        crossed: false,
        tick: None,
        tick_paise: None,
        met_crossed_touch: false,
    };
    assert_eq!(decision_touch(&pending), Some(10_150));
    pending.order.side = Side::Buy;
    assert_eq!(decision_touch(&pending), None);
    assert_eq!(pending.order.quantity(), 65);
    assert_eq!(decision_prices(script.at(&ce(), OPEN + 1)).ltp, None);
    assert_eq!(Refusal::Pending.name(), "pending");
}
