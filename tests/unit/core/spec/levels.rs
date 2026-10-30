use super::*;
use crate::spec::values::{ParamOr, Percent};

fn quote(ltp: i64, bid: i64, ask: i64) -> Quote {
    let known = |price: i64| (price != 0).then_some(price);
    Quote {
        second: 0,
        ltp: known(ltp),
        bid: known(bid),
        ask: known(ask),
        bid_qty: 1_800,
        ask_qty: 1_800,
    }
}

fn pct(ppb: i64) -> LegLevel {
    LegLevel::Pct {
        value: ParamOr::Literal(Percent(ppb)),
    }
}

fn points(paise: i64) -> LegLevel {
    LegLevel::Points {
        value_paise: ParamOr::Literal(paise),
    }
}

const QUARTER: i64 = 250_000_000;

#[test]
fn a_leg_watches_its_ltp_or_the_touch_its_exit_would_trade_at() {
    let seen = quote(10_170, 10_150, 10_190);
    assert_eq!(watched(&seen, CheckOn::Ltp, Action::Sell), Some(10_170));
    assert_eq!(watched(&seen, CheckOn::Touch, Action::Sell), Some(10_190));
    assert_eq!(watched(&seen, CheckOn::Touch, Action::Buy), Some(10_150));
    assert_eq!(
        watched(&quote(0, 10_150, 0), CheckOn::Ltp, Action::Sell),
        None
    );
    assert_eq!(
        watched(&quote(0, 10_150, 0), CheckOn::Touch, Action::Sell),
        None
    );
}

#[test]
fn a_percentage_stop_is_exact_and_a_price_at_the_level_breaches_it() {
    let stop = pct(QUARTER);
    assert!(!breached(&stop, Bound::Stop, Action::Sell, 9_685, 12_106));
    assert!(breached(&stop, Bound::Stop, Action::Sell, 9_685, 12_107));
    assert!(!breached(&stop, Bound::Stop, Action::Sell, 10_140, 12_674));
    assert!(breached(&stop, Bound::Stop, Action::Sell, 10_140, 12_675));
    assert!(breached(&stop, Bound::Stop, Action::Buy, 10_000, 7_500));
    assert!(!breached(&stop, Bound::Stop, Action::Buy, 10_000, 7_501));
    let half = pct(500_000_000);
    assert!(breached(&half, Bound::Target, Action::Sell, 10_000, 5_000));
    assert!(!breached(&half, Bound::Target, Action::Sell, 10_000, 5_001));
    assert!(breached(&half, Bound::Target, Action::Buy, 10_000, 15_000));
    assert!(!breached(&half, Bound::Target, Action::Buy, 10_000, 14_999));
}

#[test]
fn a_points_level_is_paise_from_the_entry_against_or_for_the_leg() {
    assert!(breached(
        &points(2_000),
        Bound::Stop,
        Action::Sell,
        10_000,
        12_000
    ));
    assert!(!breached(
        &points(2_000),
        Bound::Stop,
        Action::Sell,
        10_000,
        11_999
    ));
    assert!(breached(
        &points(2_000),
        Bound::Stop,
        Action::Buy,
        10_000,
        8_000
    ));
    assert!(!breached(
        &points(2_000),
        Bound::Stop,
        Action::Buy,
        10_000,
        8_001
    ));
    assert!(breached(
        &points(3_000),
        Bound::Target,
        Action::Sell,
        10_000,
        7_000
    ));
    assert!(breached(
        &points(3_000),
        Bound::Target,
        Action::Buy,
        10_000,
        13_000
    ));
    assert!(!breached(
        &points(3_000),
        Bound::Target,
        Action::Buy,
        10_000,
        12_999
    ));
    let unresolved = LegLevel::Points {
        value_paise: ParamOr::Param("sl".to_string()),
    };
    assert!(!breached(
        &unresolved,
        Bound::Stop,
        Action::Sell,
        10_000,
        1_000_000
    ));
}

#[test]
fn momentum_moves_from_the_noted_price_exactly() {
    let tenth = 100_000_000;
    let down = Momentum::PctDown {
        value: ParamOr::Literal(Percent(tenth)),
    };
    assert!(moved(&down, 10_170, 9_153));
    assert!(!moved(&down, 10_170, 9_154));
    let up = Momentum::PctUp {
        value: ParamOr::Literal(Percent(tenth)),
    };
    assert!(moved(&up, 10_000, 11_000));
    assert!(!moved(&up, 10_000, 10_999));
    let rise = Momentum::PointsUp {
        value: ParamOr::Literal(500),
    };
    assert!(moved(&rise, 10_000, 10_500));
    assert!(!moved(&rise, 10_000, 10_499));
    let fall = Momentum::PointsDown {
        value: ParamOr::Literal(500),
    };
    assert!(moved(&fall, 10_000, 9_500));
    assert!(!moved(&fall, 10_000, 9_501));
}

#[test]
fn a_re_entry_at_cost_waits_for_the_first_fill_s_price_on_the_leg_s_side() {
    assert!(came_back(Action::Sell, 10_140, 10_140));
    assert!(came_back(Action::Sell, 10_135, 10_140));
    assert!(!came_back(Action::Sell, 10_141, 10_140));
    assert!(came_back(Action::Buy, 10_140, 10_140));
    assert!(!came_back(Action::Buy, 10_139, 10_140));
}
