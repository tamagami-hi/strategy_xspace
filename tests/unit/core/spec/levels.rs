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
        oi: None,
        volume: None,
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
fn an_untraded_wing_s_ltp_is_yesterday_s_close_so_no_target_reads_it() {
    let untraded = Quote {
        volume: Some(0),
        ..quote(1_500, 400, 600)
    };
    let doubled = pct(1_000_000_000);
    let price = watched(&untraded, CheckOn::Ltp, Action::Buy);
    assert_eq!(price, None);
    assert!(!price.is_some_and(|price| breached(&doubled, Bound::Target, Action::Buy, 500, price)));
    assert_eq!(watched(&untraded, CheckOn::Touch, Action::Buy), Some(400));
    let traded = Quote {
        volume: Some(3),
        ..untraded
    };
    assert_eq!(watched(&traded, CheckOn::Ltp, Action::Buy), Some(1_500));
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

fn steps(x: i64, y: i64) -> Trailing {
    Trailing {
        x: TrailStep::Points {
            value_paise: ParamOr::Literal(x),
        },
        y: TrailStep::Points {
            value_paise: ParamOr::Literal(y),
        },
    }
}

fn lock(at: i64, profit: i64, every: i64, by: i64) -> LockAndTrail {
    LockAndTrail {
        lock_at_paise: ParamOr::Literal(at),
        lock_profit_paise: ParamOr::Literal(profit),
        trail_every_paise: ParamOr::Literal(every),
        trail_by_paise: ParamOr::Literal(by),
    }
}

fn paise(level: i64) -> i128 {
    entry_level(level)
}

#[test]
fn a_premium_level_is_the_same_price_whatever_the_entry() {
    let level = LegLevel::Premium {
        level_paise: ParamOr::Literal(12_000),
    };
    assert_eq!(
        scaled_level(&level, Bound::Stop, Action::Sell, 10_000),
        Some(paise(12_000))
    );
    assert!(breached(&level, Bound::Stop, Action::Sell, 1, 12_000));
    assert!(!breached(&level, Bound::Stop, Action::Sell, 1, 11_999));
    assert!(breached(&level, Bound::Stop, Action::Buy, 1, 12_000));
    assert!(!breached(&level, Bound::Stop, Action::Buy, 1, 12_001));
    assert!(breached(&level, Bound::Target, Action::Sell, 1, 12_000));
    assert!(breached(&level, Bound::Target, Action::Buy, 1, 12_000));
}

#[test]
fn a_trail_moves_the_initial_stop_by_whole_steps_of_the_best_move_in_the_leg_s_favour() {
    let rule = steps(900, 500);
    let at = |best| trailed(&rule, Action::Sell, 10_000, paise(13_000), best);
    assert_eq!(at(899), Some(paise(13_000)));
    assert_eq!(at(900), Some(paise(12_500)));
    assert_eq!(at(1_799), Some(paise(12_500)));
    assert_eq!(at(1_800), Some(paise(12_000)));
    assert_eq!(
        trailed(&rule, Action::Buy, 10_000, paise(8_000), 1_800),
        Some(paise(9_000))
    );
}

#[test]
fn a_trail_in_percent_counts_steps_of_the_entry_exactly() {
    let rule = Trailing {
        x: TrailStep::Pct {
            value: ParamOr::Literal(Percent(100_000_000)),
        },
        y: TrailStep::Pct {
            value: ParamOr::Literal(Percent(50_000_000)),
        },
    };
    let at = |best| trailed(&rule, Action::Sell, 10_145, paise(12_000), best);
    assert_eq!(at(1_014), Some(paise(12_000)));
    let one_step = paise(12_000) - 10_145 * 50_000_000;
    assert_eq!(at(1_015), Some(one_step));
}

#[test]
fn a_lock_keeps_nothing_until_its_profit_then_keeps_it_and_trails_in_steps() {
    let rule = lock(2_000, 500, 1_000, 300);
    let at = |best| locked(&rule, Action::Sell, 10_000, best);
    assert_eq!(at(1_999), None);
    assert_eq!(at(2_000), Some(paise(9_500)));
    assert_eq!(at(2_999), Some(paise(9_500)));
    assert_eq!(at(3_000), Some(paise(9_200)));
    assert_eq!(
        locked(&rule, Action::Buy, 10_000, 3_000),
        Some(paise(10_800))
    );
}

#[test]
fn the_tighter_stop_is_the_lower_for_a_sold_leg_and_the_higher_for_a_bought_one() {
    assert_eq!(tighter(Action::Sell, 7, 9), 7);
    assert_eq!(tighter(Action::Buy, 7, 9), 9);
}

#[test]
fn a_favourable_move_is_down_for_a_sold_leg_and_up_for_a_bought_one() {
    assert_eq!(favourable(Action::Sell, 10_000, 9_000), 1_000);
    assert_eq!(favourable(Action::Buy, 10_000, 9_000), -1_000);
}
