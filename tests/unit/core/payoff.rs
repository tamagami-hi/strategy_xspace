use super::*;
use crate::metrics::stats::distribution::normal_cdf;

const LOT: f64 = 65.0;
const CLOSE: f64 = 1e-6;
const FORWARD: f64 = 24_567.06;
const SIGMA: f64 = 0.12;
const YEARS: f64 = 6.0 / 365.0;

fn sold(shape: Shape, entry: f64) -> Position {
    Position {
        shape,
        units: -LOT,
        entry,
    }
}

fn bought(shape: Shape, entry: f64) -> Position {
    Position {
        shape,
        units: LOT,
        entry,
    }
}

fn call(strike: f64) -> Shape {
    Shape::Call { strike }
}

fn put(strike: f64) -> Shape {
    Shape::Put { strike }
}

fn book(positions: Vec<Position>) -> Payoff {
    Payoff {
        positions,
        booked: 0.0,
    }
}

fn short_straddle() -> Payoff {
    book(vec![
        sold(call(24_500.0), 150.0),
        sold(put(24_500.0), 120.0),
    ])
}

fn iron_condor() -> Payoff {
    book(vec![
        bought(put(24_000.0), 30.0),
        sold(put(24_250.0), 70.0),
        sold(call(24_850.0), 60.0),
        bought(call(25_100.0), 25.0),
    ])
}

fn near(found: f64, worked: f64) {
    assert!((found - worked).abs() < CLOSE, "{found} is not {worked}");
}

fn bounded(extreme: Extreme) -> f64 {
    match extreme {
        Extreme::Bounded(value) => value,
        Extreme::Unbounded => panic!("unbounded where a bound was worked"),
    }
}

fn lognormal() -> Lognormal {
    Lognormal {
        forward: FORWARD,
        sigma: SIGMA,
        years: YEARS,
    }
}

fn below(spot: f64) -> f64 {
    let spread = SIGMA * YEARS.sqrt();
    normal_cdf(((spot / FORWARD).ln() + SIGMA * SIGMA * YEARS / 2.0) / spread)
}

#[test]
fn a_short_straddle_breaks_even_at_the_strike_less_and_plus_its_credit() {
    let payoff = short_straddle();
    let credit = 150.0 + 120.0;
    let breakevens = payoff.breakevens();
    assert_eq!(breakevens.len(), 2, "{breakevens:?}");
    near(breakevens[0], 24_500.0 - credit);
    near(breakevens[1], 24_500.0 + credit);
    near(bounded(payoff.max_profit()), credit * LOT);
    near(payoff.at_expiry(24_500.0), 17_550.0);
    assert_eq!(payoff.max_loss(), Extreme::Unbounded);
}

#[test]
fn an_iron_condor_keeps_its_credit_between_its_short_strikes_and_loses_the_wing_less_it() {
    let payoff = iron_condor();
    let credit = 70.0 + 60.0 - 30.0 - 25.0;
    let wing = 250.0;
    let breakevens = payoff.breakevens();
    assert_eq!(breakevens.len(), 2, "{breakevens:?}");
    near(breakevens[0], 24_250.0 - credit);
    near(breakevens[1], 24_850.0 + credit);
    near(bounded(payoff.max_profit()), credit * LOT);
    near(bounded(payoff.max_loss()), -(wing - credit) * LOT);
    near(bounded(payoff.max_profit()), 4_875.0);
    near(bounded(payoff.max_loss()), -11_375.0);
    let ratio = risk_reward(payoff.max_profit(), payoff.max_loss()).unwrap();
    near(ratio, 4_875.0 / 11_375.0);
}

#[test]
fn the_iron_condor_s_pop_is_the_lognormal_chance_of_ending_between_its_breakevens() {
    let payoff = iron_condor();
    let worked = below(24_925.0) - below(24_175.0);
    let found = pop(&payoff, &lognormal());
    near(found, worked);
    assert!((found - 0.678_747_932_022_109_4).abs() < 1e-9, "{found}");
    let intervals = payoff.profitable();
    assert_eq!(intervals.len(), 1, "{intervals:?}");
    near(intervals[0].from, 24_175.0);
    near(intervals[0].to.unwrap(), 24_925.0);
}

#[test]
fn a_naked_short_call_s_max_loss_is_unbounded_and_its_pop_runs_to_its_breakeven() {
    let payoff = book(vec![sold(call(24_850.0), 50.0)]);
    assert_eq!(payoff.max_loss(), Extreme::Unbounded);
    near(bounded(payoff.max_profit()), 50.0 * LOT);
    let breakevens = payoff.breakevens();
    assert_eq!(breakevens.len(), 1, "{breakevens:?}");
    near(breakevens[0], 24_900.0);
    assert_eq!(risk_reward(payoff.max_profit(), payoff.max_loss()), None);
    let intervals = payoff.profitable();
    assert_eq!(intervals[0].from, 0.0);
    near(pop(&payoff, &lognormal()), below(24_900.0));
}

#[test]
fn a_naked_short_put_s_max_loss_is_bounded_where_the_spot_reaches_nothing() {
    let payoff = book(vec![sold(put(24_250.0), 40.0)]);
    near(bounded(payoff.max_loss()), (40.0 - 24_250.0) * LOT);
    near(bounded(payoff.max_profit()), 40.0 * LOT);
    near(payoff.breakevens()[0], 24_210.0);
}

#[test]
fn a_long_future_is_unbounded_above_and_loses_its_entry_at_nothing() {
    let future = Position {
        shape: Shape::Linear { carry: 1.0 },
        units: LOT,
        entry: 24_600.0,
    };
    let payoff = book(vec![future]);
    assert_eq!(payoff.max_profit(), Extreme::Unbounded);
    near(bounded(payoff.max_loss()), -24_600.0 * LOT);
    near(payoff.breakevens()[0], 24_600.0);
    near(payoff.at_expiry(24_700.0), 100.0 * LOT);
}

#[test]
fn a_later_future_is_carried_to_the_horizon() {
    let future = Position {
        shape: Shape::Linear { carry: 1.01 },
        units: -LOT,
        entry: 24_745.0,
    };
    let payoff = book(vec![future]);
    near(payoff.at_expiry(24_500.0), 0.0);
    near(payoff.breakevens()[0], 24_500.0);
    assert_eq!(payoff.max_loss(), Extreme::Unbounded);
}

#[test]
fn booked_profit_lifts_the_whole_payoff() {
    let mut payoff = iron_condor();
    payoff.booked = 1_000.0;
    near(bounded(payoff.max_profit()), 5_875.0);
    near(bounded(payoff.max_loss()), -10_375.0);
    near(payoff.at_expiry(24_500.0), 5_875.0);
}

#[test]
fn a_book_that_never_profits_has_no_breakeven_and_no_chance() {
    let payoff = book(vec![
        bought(call(24_850.0), 50.0),
        sold(call(24_850.0), 40.0),
    ]);
    assert!(payoff.breakevens().is_empty());
    assert!(payoff.profitable().is_empty());
    assert_eq!(pop(&payoff, &lognormal()), 0.0);
    assert_eq!(risk_reward(payoff.max_profit(), payoff.max_loss()), None);
}

#[test]
fn the_spot_range_spans_eight_percent_either_side_in_two_hundred_steps() {
    let range = spot_range(24_500.0);
    assert_eq!(range.len(), STEPS + 1);
    near(range[0], 24_500.0 * 0.92);
    near(range[STEPS / 2], 24_500.0);
    near(range[STEPS], 24_500.0 * 1.08);
    near(range[1] - range[0], 24_500.0 * 0.16 / 200.0);
}
