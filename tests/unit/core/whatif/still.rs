use super::*;
use crate::whatif::average::Settling;
use crate::whatif::cut::tests::{chain, moment, smile, value};
use crate::whatif::cut::{Prices, cut};

const FORWARD: f64 = 25_000.0;
const INDEX: f64 = 24_950.0;

fn start() -> Moment {
    Moment {
        index: INDEX,
        ..moment()
    }
}

fn later() -> Moment {
    let start = start();
    Moment {
        tau: start.tau * 0.6,
        years: start.years * 0.75,
        ..start
    }
}

fn seen() -> Cut {
    let prices = Prices::traded(&chain(FORWARD, start(), smile));
    cut(&prices, start()).unwrap()
}

fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-6, "{found} for {expected}");
}

#[test]
fn a_premium_is_what_it_is_worth_now_from_the_forward_and_its_time_value() {
    let cut = seen();
    let still = Still::new(&cut, Rule::Moves);
    let settles_at = cut.settles_at();
    assert!((settles_at - FORWARD).abs() < 1.0);
    for (side, strike, worth) in [
        (Side::Call, 24_900.0, settles_at - 24_900.0),
        (Side::Call, 24_950.0, settles_at - 24_950.0),
        (Side::Put, 24_950.0, 0.0),
        (Side::Put, 25_100.0, 25_100.0 - settles_at),
        (Side::Call, 25_100.0, 0.0),
    ] {
        let premium = still.premium(side, strike).unwrap();
        near(premium.worth, worth);
        let price = predict(&cut, Rule::Moves, start(), side, strike).unwrap();
        near(premium.worth + premium.time, price);
        assert!(premium.time > 0.0, "{side:?} {strike}: {}", premium.time);
    }
}

#[test]
fn time_takes_the_price_now_less_the_price_later_with_the_forward_where_it_stands() {
    let cut = seen();
    let (strike, now, later) = (24_800.0, start(), later());
    let priced = |at: Moment, sigma| value(Side::Put, cut.forward, strike, at, sigma);
    let x = |at: Moment| (strike / cut.forward).ln() / at.tau.sqrt();
    let (kept, moved) = (cut.at(x(now)).unwrap(), cut.at(x(later)).unwrap());
    assert!(moved > kept);
    let takes = |rule| Still::new(&cut, rule).takes(later, Side::Put, strike);
    let first = priced(now, kept);
    near(takes(Rule::Keeps).unwrap(), first - priced(later, kept));
    near(takes(Rule::Moves).unwrap(), first - priced(later, moved));
    let beyond = Still::new(&cut, Rule::Moves).takes(later, Side::Put, 20_000.0);
    assert_eq!(beyond, None);
}

#[test]
fn until_the_expiry_time_takes_the_whole_time_value() {
    let cut = seen();
    let expiry = |settling| Moment {
        tau: 0.0,
        years: 0.0,
        settling,
        ..start()
    };
    let averaged = Settling::Part {
        left: 0.0,
        mean: cut.settles_at(),
    };
    let still = Still::new(&cut, Rule::Moves);
    for settling in [Settling::Whole, averaged] {
        for side in [Side::Call, Side::Put] {
            for strike in [24_900.0, 25_000.0, 25_100.0] {
                let premium = still.premium(side, strike).unwrap();
                near(
                    still.takes(expiry(settling), side, strike).unwrap(),
                    premium.time,
                );
            }
        }
    }
}
