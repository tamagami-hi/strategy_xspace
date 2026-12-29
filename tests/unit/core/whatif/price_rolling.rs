use super::rolling::{in_paise, nearest_listed};
use super::tests::{Play, play};
use super::*;
use crate::whatif::behind::tests::{REMEMBERS, RULE};
use crate::whatif::paths::{Dice, paths};
use std::collections::BTreeMap;

const DICE: Dice = Dice {
    seed: 8,
    paths: 53,
    least_past_days: 1,
};

#[test]
fn the_strike_is_the_listed_one_nearest_to_the_index_and_of_two_as_near_the_lower() {
    let listed = in_paise(&[24_900.0, 24_950.0, 25_000.0]);
    assert_eq!(listed, [2_490_000, 2_495_000, 2_500_000]);
    let at = |index: f64| nearest_listed(&listed, index);
    assert_eq!(at(24_974.99), Some(24_950.0));
    assert_eq!(at(24_975.0), Some(24_950.0));
    assert_eq!(at(24_975.01), Some(25_000.0));
    assert_eq!(at(25_025.0), Some(25_000.0));
    assert_eq!([25_025.01, 24_874.99, f64::NAN].map(at), [None; 3]);
}

#[test]
fn on_every_path_and_minute_it_is_the_call_and_the_put_at_that_path_s_own_strike() {
    for days_left in [0, 1] {
        let Play { world, today } = play(days_left);
        let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
        let drawn = paths(&known, &behind, &RULE, DICE).unwrap();
        let pricer = Pricer::new(&known, &behind, &drawn, &RULE).unwrap();
        let listed = &known.prices().strikes;
        let rolling = pricer.rolling_straddle(listed);
        assert_eq!(rolling.len(), 53 * 316);
        let of = |strike: f64| {
            let sides = [Side::Call, Side::Put];
            sides.map(|side| pricer.contract(Contract { side, strike }).values)
        };
        let each = listed.iter().map(|strike| (*strike as i64, of(*strike)));
        let each: BTreeMap<i64, [Vec<f32>; 2]> = each.collect();
        let paise = in_paise(listed);
        let (mut strikes, mut off) = (Vec::new(), 0);
        for (at, found) in rolling.iter().enumerate() {
            let spot = f64::from(drawn.spot(at / 53)[at % 53]);
            let Some(strike) = nearest_listed(&paise, spot) else {
                assert!(found.is_nan(), "{at}");
                off += 1;
                continue;
            };
            let [calls, puts] = &each[&(strike as i64)];
            assert_eq!(*found, calls[at] + puts[at], "{at}");
            strikes.push(strike as i64);
        }
        assert!(off < strikes.len() / 10, "{off}");
        strikes.sort_unstable();
        strikes.dedup();
        assert!(strikes.len() > 3, "{strikes:?}");
    }
}

#[test]
fn a_straddle_is_its_call_and_its_put_of_the_same_strike_to_the_last_bit() {
    for days_left in [0, 1] {
        let Play { world, today } = play(days_left);
        let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
        let drawn = paths(&known, &behind, &RULE, DICE).unwrap();
        let pricer = Pricer::new(&known, &behind, &drawn, &RULE).unwrap();
        for strike in [24_950.0, 25_000.0, 30_000.0] {
            let of = |side| pricer.contract(Contract { side, strike });
            let [call, put] = [Side::Call, Side::Put].map(of);
            let sums = call.values.iter().zip(&put.values);
            let sums: Vec<u32> = sums.map(|(call, put)| (call + put).to_bits()).collect();
            let both = pricer.straddle(strike);
            let found: Vec<u32> = both.values.iter().map(|value| value.to_bits()).collect();
            assert_eq!(found, sums);
            assert_eq!((both.beyond, both.unpriced), (call.beyond, call.unpriced));
        }
    }
}
