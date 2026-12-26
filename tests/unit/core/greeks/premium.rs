use super::*;
use crate::greeks::black76;
use crate::greeks::priced::{number, reference, side_of};

fn both(side: Side, [forward, strike, years, rate]: [f64; 4], sigma: f64) -> [Option<u64>; 2] {
    let alone = Premium::new(side, forward, strike, years, rate).at(sigma);
    let with_greeks = black76(side, forward, strike, years, rate, sigma);
    [
        alone.map(f64::to_bits),
        with_greeks.ok().map(|values| values.price.to_bits()),
    ]
}

#[test]
fn every_reference_price_is_the_one_that_comes_with_the_greeks_to_the_bit() {
    for case in reference() {
        let of = ["forward", "strike", "years", "rate"].map(|name| number(&case, name));
        let [alone, with_greeks] = both(side_of(&case), of, number(&case, "sigma"));
        assert_eq!(alone, with_greeks, "{case}");
        assert!(alone.is_some());
    }
}

#[test]
fn far_out_and_in_the_last_minutes_it_is_the_same_to_the_bit_too() {
    let mut worthless = 0;
    for side in [Side::Call, Side::Put] {
        for strike in (17_500..=32_500).step_by(250) {
            for minutes in [0.01, 1.0, 15.0, 375.0, 10_000.0] {
                for sigma in [1e-4, 0.03, 0.11, 0.45, 2.5] {
                    let of = [25_013.35, f64::from(strike), minutes / 525_600.0, 0.055];
                    let [alone, with_greeks] = both(side, of, sigma);
                    assert_eq!(alone, with_greeks, "{side:?} {of:?} {sigma}");
                    worthless += usize::from(alone == Some(0.0_f64.to_bits()));
                }
            }
        }
    }
    assert!(worthless > 100, "{worthless}");
}

#[test]
fn a_volatility_that_is_no_number_or_none_prices_nothing() {
    for sigma in [0.0, -0.1, f64::NAN, f64::INFINITY] {
        let of = [25_000.0, 25_100.0, 0.01, 0.06];
        assert_eq!(both(Side::Call, of, sigma), [None, None]);
    }
}
