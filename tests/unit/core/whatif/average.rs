use super::*;
use crate::archive::chain::columns::Side;
use crate::clock::unix_second;
use crate::whatif::clock::tests::{auctioned, clock, three};
use crate::whatif::cut::tests::{cell, value};
use crate::whatif::cut::{Prices, cut};
use crate::whatif::rules::{Rule, predict};
use time::Date;
use time::macros::{date, time};

const EXPIRY: Date = date!(2023 - 03 - 02);
const INDEX: f64 = 25_000.0;
const RATE: f64 = 0.055;

fn at(time: time::Time) -> u64 {
    unix_second(EXPIRY, time)
}

fn minutes(price: impl Fn(u64) -> f64) -> Minutes {
    let (from, to) = (at(time!(9:15)), at(time!(15:30)));
    let closes = (from / 60 + 1..=to / 60).map(|minute| (minute * 60, price(minute * 60)));
    Minutes::made([], closes)
}

fn moment(minutes: &Minutes, second: u64) -> Moment {
    let clock = clock(three(), &[EXPIRY]).unwrap();
    Moment::at(&clock, minutes, (RATE, at(time!(15:30))), second).unwrap()
}

#[test]
fn an_at_the_money_option_at_the_window_s_start_is_worth_58_hundredths_of_the_plain_formula() {
    let clock = clock(three(), &[EXPIRY]).unwrap();
    let averaged = moment(&minutes(|_| INDEX), at(time!(15:00)));
    let plain = Moment {
        tau: clock.between(at(time!(15:00)), at(time!(15:30))),
        ..averaged
    };
    let priced = |moment| value(Side::Call, INDEX, INDEX, moment, 0.0075);
    let share = priced(averaged) / priced(plain);
    assert!((share - 0.5774).abs() < 0.001, "{share}");
}

#[test]
fn inside_the_window_the_part_that_is_known_is_known_and_the_rest_moves() {
    let first_half = |second| match second <= at(time!(15:15)) {
        true => 25_050.0,
        false => INDEX,
    };
    let held = minutes(first_half);
    let half = moment(&held, at(time!(15:15)));
    assert_eq!(
        half.settling,
        Settling::Part {
            left: 0.5,
            mean: 25_050.0
        }
    );
    assert_eq!(half.settling.strike(25_025.0), INDEX);
    let end = moment(&held, at(time!(15:30)));
    assert_eq!(
        end.settling,
        Settling::Part {
            left: 0.0,
            mean: 25_025.0
        }
    );
    assert_eq!(end.tau, 0.0);
}

#[test]
fn before_the_window_and_on_a_date_without_one_nothing_is_averaged() {
    let held = minutes(|_| INDEX);
    assert_eq!(moment(&held, at(time!(14:59))).settling, Settling::Whole);
    let august = date!(2026 - 08 - 04);
    let past = auctioned([Some(0.01); 3]);
    let clock = clock(past, &[august]).unwrap();
    let second = unix_second(august, time!(15:10));
    let held = Minutes::made([], [(second, INDEX)]);
    assert_eq!(Settling::at(&clock, &held, second), Some(Settling::Whole));
}

#[test]
fn a_window_with_a_minute_missing_is_unknown_and_one_whose_index_stands_still_is_not() {
    let clock = clock(three(), &[EXPIRY]).unwrap();
    let whole: Vec<(u64, f64)> = minutes(|_| INDEX).within(0, u64::MAX).collect();
    let gone = at(time!(15:05));
    let settling = |held: &[(u64, f64)], second| {
        let held = Minutes::made([], held.iter().copied());
        Settling::at(&clock, &held, second)
    };
    let still = Settling::Part {
        left: 2.0 / 3.0,
        mean: INDEX,
    };
    let second = at(time!(15:10));
    assert_eq!(settling(&whole, second), Some(still));
    let mut without = whole.clone();
    without.retain(|(second, _)| *second != gone);
    assert_eq!(without.len() + 1, whole.len());
    for missed in [second, at(time!(15:30))] {
        assert_eq!(settling(&without, missed), None, "{missed}");
    }
    assert!(
        settling(&without, gone - 60).is_some(),
        "it is not missed yet"
    );
    assert_eq!(settling(&[], second), None);
}

#[test]
fn a_chain_inside_the_window_is_read_on_what_is_still_to_come() {
    let held = minutes(|second| match second <= at(time!(15:10)) {
        true => 25_030.0,
        false => INDEX,
    });
    let now = moment(&held, at(time!(15:20)));
    let Settling::Part { left, mean } = now.settling else {
        panic!("the window has begun");
    };
    let known = 0.0075;
    let strikes: Vec<f64> = (0..9)
        .map(|step| 24_992.0 + 5.0 * f64::from(step))
        .collect();
    let price = |side: Side, strike: f64| {
        let rest = (strike - (1.0 - left) * mean) / left;
        let price = left * value(side, now.index, rest, now, known);
        cell(price, 100).close().map(|paise| paise as f64 / 100.0)
    };
    let prices = Prices {
        calls: strikes.iter().map(|k| price(Side::Call, *k)).collect(),
        puts: strikes.iter().map(|k| price(Side::Put, *k)).collect(),
        strikes,
    };
    let cut = cut(&prices, now).unwrap();
    assert_eq!(cut.forward, INDEX);
    assert!((cut.height - known).abs() < 2e-4, "{}", cut.height);
    let back = predict(&cut, Rule::Moves, now, Side::Put, 25_002.0).unwrap();
    let real = prices.puts[2].unwrap();
    assert!((back - real).abs() < 0.02, "{back} for {real}");
}

#[test]
fn at_the_settlement_an_option_is_worth_what_the_mean_leaves_it() {
    let held = minutes(|second| match second <= at(time!(15:15)) {
        true => 25_050.0,
        false => INDEX,
    });
    let start = moment(&held, at(time!(14:30)));
    let frame = crate::whatif::cut::tests::chain(25_050.0, start, |_| 0.0075);
    let cut = cut(&Prices::traded(&frame), start).unwrap();
    let end = moment(&held, at(time!(15:30)));
    let worth = |side, strike| predict(&cut, Rule::Keeps, end, side, strike).unwrap();
    assert_eq!(worth(Side::Call, 25_015.0), 10.0);
    assert_eq!(worth(Side::Put, 25_015.0), 0.0);
    assert_eq!(worth(Side::Put, 25_040.0), 15.0);
}

#[test]
fn if_nothing_moves_the_expected_settlement_stays_where_it_is_through_the_window() {
    let clock = clock(three(), &[EXPIRY]).unwrap();
    let life = (RATE, at(time!(15:30)));
    let forward = INDEX + 12.0;
    let whole = Moment {
        index: INDEX,
        ..Moment::at(&clock, &minutes(|_| INDEX), life, at(time!(14:00))).unwrap()
    };
    let standing = |now: Moment, time| Moment::standing(&clock, life, (now, forward), at(time));
    assert_eq!(standing(whole, time!(15:00)).settling, Settling::Whole);
    let half = standing(whole, time!(15:15));
    let expected = Settling::Part {
        left: 0.5,
        mean: forward,
    };
    assert_eq!((half.settling, half.index), (expected, INDEX));
    assert_eq!(half.tau, clock.left(at(time!(15:15))));
    assert_eq!(half.years, years(at(time!(15:15)), at(time!(15:30))));
    let known = Moment {
        settling: Settling::Part {
            left: 0.5,
            mean: INDEX - 40.0,
        },
        ..half
    };
    let settles_at = known.settling.forward(forward);
    for (time, left) in [(time!(15:20), 1.0 / 3.0), (time!(15:30), 0.0)] {
        let later = standing(known, time).settling;
        assert!((later.forward(forward) - settles_at).abs() < 1e-9);
        assert!((later.share() - left).abs() < 1e-12);
    }
}
