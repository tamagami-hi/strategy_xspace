use super::*;
use crate::archive::chain::columns::Side;
use crate::greeks::black76;
use crate::greeks::premium::Premium;
use crate::greeks::priced::{number, reference, side_of};

const TO_A_TEN_BILLIONTH: f64 = 1e-10;
const FAR_OUT: f64 = 7.1;

fn one(side: Side, [forward, strike, years, rate]: [f64; 4], sigma: f64) -> f64 {
    let values = black76(side, forward, strike, years, rate, sigma);
    values.unwrap().price
}

#[test]
fn every_reference_price_is_the_one_formula_s_to_a_ten_billionth_of_a_rupee() {
    let mut seen = 0;
    for case in reference() {
        let of = ["forward", "strike", "years", "rate"].map(|name| number(&case, name));
        let (side, sigma) = (side_of(&case), number(&case, "sigma"));
        let [forward, strike, years, rate] = of;
        let sigmas = each(|lane| sigma * (1.0 + lane as f64 / 10.0));
        let found = Premium::new(side, forward, strike, years, rate).at_each(&sigmas);
        for (sigma, found) in sigmas.into_iter().zip(found) {
            let off = (found - one(side, of, sigma)).abs();
            assert!(off < TO_A_TEN_BILLIONTH, "{case} {sigma}: {off:e}");
            seen += 1;
        }
    }
    assert!(seen > 100, "{seen}");
}

#[test]
fn far_out_in_the_last_minutes_and_with_a_rate_it_is_the_one_formula_s_too() {
    let (mut worthless, mut far, mut worst) = (0, 0, 0.0_f64);
    for side in [Side::Call, Side::Put] {
        for strike in (17_500..=32_500).step_by(125) {
            for minutes in [0.01, 1.0, 15.0, 375.0, 10_000.0] {
                let of = [25_013.35, f64::from(strike), minutes / 525_600.0, 0.055];
                let [forward, strike, years, rate] = of;
                let sigmas = [1e-4, 0.03, 0.08, 0.11, 0.2, 0.45, 1.1, 2.5];
                let found = Premium::new(side, forward, strike, years, rate).at_each(&sigmas);
                for (sigma, found) in sigmas.into_iter().zip(found) {
                    assert!(found >= 0.0, "{side:?} {strike} {sigma}: {found:e}");
                    worst = worst.max((found - one(side, of, sigma)).abs());
                    worthless += usize::from(found == 0.0);
                    let away = (forward / strike).ln().abs() / (sigma * years.sqrt());
                    far += usize::from(away > FAR_OUT && away < NOTHING_LEFT);
                }
            }
        }
    }
    assert!(worst < TO_A_TEN_BILLIONTH, "{worst:e}");
    assert!(worthless > 100 && far > 100, "{worthless} {far}");
}

#[test]
fn a_price_hangs_on_its_own_lane_alone_near_beside_far() {
    let near = each(|lane| 0.1 + lane as f64 / 50.0);
    let mut mixed = near;
    mixed[3] = 1e-4;
    let of =
        |sigmas: &Lanes| Premium::new(Side::Put, 25_000.0, 24_800.0, 0.002, 0.06).at_each(sigmas);
    let (alone, beside) = (of(&near), of(&mixed));
    for lane in (0..WIDE).filter(|lane| *lane != 3) {
        assert_eq!(alone[lane].to_bits(), beside[lane].to_bits());
        assert_eq!(of(&[near[lane]; WIDE])[0].to_bits(), alone[lane].to_bits());
    }
    assert!(beside[3] < alone[3]);
}

#[test]
fn eight_options_of_their_own_are_priced_each_by_its_own_forward_and_strike() {
    let forward = each(|lane| 24_700.0 + 90.0 * lane as f64);
    let strike = each(|lane| 25_300.0 - 70.0 * lane as f64);
    let (years, rate, sigma) = (0.004_f64, 0.065, 0.13);
    let [found] = prices(
        [1.0],
        &Asked {
            discount: (-rate * years).exp(),
            forward: &forward,
            strike: &strike,
            away: &each(|lane| (forward[lane] / strike[lane]).ln()),
            spread: &[sigma * years.sqrt(); WIDE],
        },
    );
    for lane in 0..WIDE {
        let of = [forward[lane], strike[lane], years, rate];
        let off = (found[lane] - one(Side::Call, of, sigma)).abs();
        assert!(off < TO_A_TEN_BILLIONTH, "{lane}: {off:e}");
    }
}

#[test]
fn a_call_and_a_put_made_in_one_go_are_those_made_each_by_itself_to_the_last_bit() {
    let (forward, strike) = (
        [25_013.35; WIDE],
        each(|lane| 24_300.0 + 210.0 * lane as f64),
    );
    for spread in [1e-9, 0.002, 0.02, 0.3] {
        let asked = Asked {
            discount: 0.998,
            forward: &forward,
            strike: &strike,
            away: &each(|lane| (forward[lane] / strike[lane]).ln()),
            spread: &[spread; WIDE],
        };
        let [call, put] = prices([1.0, -1.0], &asked);
        assert_eq!(
            [[call], [put]],
            [prices([1.0], &asked), prices([-1.0], &asked)]
        );
        for lane in 0..WIDE {
            let parity = 0.998 * (forward[lane] - strike[lane]);
            assert!(
                (call[lane] - put[lane] - parity).abs() < 1e-8,
                "{spread} {lane}"
            );
        }
    }
}

#[test]
fn its_exponential_is_the_library_s_to_the_last_digits() {
    for part in 0..90_000 {
        let from = -f64::from(part) / 128.0;
        let of = each(|lane| from - lane as f64 / 1_000.0);
        for (of, found) in of.into_iter().zip(exp(of)) {
            let off = found / of.exp() - 1.0;
            assert!(off.abs() < 1e-15, "{of}: {off:e}");
        }
    }
}

#[test]
fn with_next_to_no_spread_left_no_price_falls_under_nothing() {
    let mut worthless = 0;
    for spread in [1e-13, 1e-11, 1e-9, 1e-7] {
        for far in -40..=40 {
            let away = each(|lane| (f64::from(far) + lane as f64 / 8.0) * spread);
            let strike = each(|lane| 25_013.35 * (-away[lane]).exp());
            let asked = Asked {
                discount: 1.0,
                forward: &[25_013.35; WIDE],
                strike: &strike,
                away: &away,
                spread: &[spread; WIDE],
            };
            for found in prices([1.0, -1.0], &asked).as_flattened() {
                assert!(*found >= 0.0, "{spread} {far}: {found:e}");
                worthless += usize::from(*found == 0.0);
            }
        }
    }
    assert!(worthless > 100, "{worthless}");
}
