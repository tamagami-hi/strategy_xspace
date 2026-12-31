use super::rolling::{Nearest, in_paise, nearest_listed};
use super::tests::{Play, play};
use super::*;
use crate::whatif::behind::tests::{REMEMBERS, RULE};
use crate::whatif::judging::WHOLE;
use crate::whatif::paths::{Dice, paths};
use std::collections::BTreeMap;

const DICE: Dice = Dice {
    seed: 8,
    paths: 53,
    least_past_days: 1,
};

#[test]
fn the_strike_is_the_listed_one_nearest_to_a_level_and_of_two_as_near_the_lower() {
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
        let (mut strikes, mut off, mut apart) = (Vec::new(), 0, 0);
        for (at, found) in rolling.iter().enumerate() {
            let spot = f64::from(drawn.spot(at / 53)[at % 53]);
            let forward = spot * pricer.carried(at % 53, at / 53);
            let Some(strike) = nearest_listed(&paise, forward) else {
                assert!(found.is_nan(), "{at}");
                off += 1;
                continue;
            };
            let [calls, puts] = &each[&(strike as i64)];
            assert_eq!(*found, calls[at] + puts[at], "{at}");
            strikes.push(strike as i64);
            apart += usize::from(nearest_listed(&paise, spot) != Some(strike));
        }
        assert!(off < strikes.len() / 10, "{off}");
        assert_eq!(apart > strikes.len() / 2, days_left == 1, "{apart}");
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

#[test]
fn where_a_path_changes_its_strike_the_straddle_hardly_jumps() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let drawn = paths(&known, &behind, &RULE, DICE).unwrap();
    let pricer = Pricer::new(&known, &behind, &drawn, &RULE).unwrap();
    let paise = in_paise(&known.prices().strikes);
    let each = known.prices().strikes.iter();
    let each = each.map(|strike| (*strike as i64, pricer.straddle(*strike).values));
    let each: BTreeMap<i64, Vec<f32>> = each.collect();
    let jump = |carries: bool| {
        let mut jumps = Vec::new();
        for path in 0..53 {
            let strike = |minute: usize| {
                let spot = f64::from(drawn.spot(minute)[path]);
                let by = if carries {
                    pricer.carried(path, minute)
                } else {
                    1.0
                };
                nearest_listed(&paise, spot * by).map(|strike| strike as i64)
            };
            for minute in 1..300 {
                let (Some(before), Some(now)) = (strike(minute - 1), strike(minute)) else {
                    continue;
                };
                if before != now {
                    let at = minute * 53 + path;
                    jumps.push((each[&now][at] - each[&before][at]).abs());
                }
            }
        }
        assert!(jumps.len() > 100, "{}", jumps.len());
        jumps.iter().sum::<f32>() / jumps.len() as f32
    };
    let (by_the_forward, by_the_index) = (jump(true), jump(false));
    assert!(
        by_the_forward < by_the_index / 4.0,
        "{by_the_forward} {by_the_index}"
    );
}

fn searched(listed: &[i64], index: f64) -> u64 {
    nearest_listed(listed, index).unwrap_or(f64::NAN).to_bits()
}

#[test]
fn from_any_strike_before_it_finds_the_one_a_search_of_the_whole_list_finds() {
    let even = [100, 105, 110, 115, 120, 125].map(|strike| strike * 10);
    let uneven = [1_000, 1_010, 1_015, 1_100, 1_101, 1_103, 1_250];
    let lists: [&[i64]; 6] = [&even, &uneven, &uneven[..2], &uneven[..1], &[], &[-7, 0, 3]];
    for listed in lists {
        let nearest = Nearest::of(listed);
        for paise in -200..=1_500 {
            let index = f64::from(paise) / 100.0;
            for before in 0..listed.len().max(1) {
                let mut held = before;
                let found = nearest.near(&mut held, index).to_bits();
                assert_eq!(
                    found,
                    searched(listed, index),
                    "{listed:?} {index} {before}"
                );
            }
        }
        for index in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300] {
            assert!(nearest.near(&mut 0, index).is_nan());
        }
    }
}

#[test]
fn a_path_that_jumps_over_strikes_or_leaves_the_list_and_comes_back_is_found_again() {
    let listed = in_paise(&[24_000.0, 24_050.0, 24_100.0, 24_200.0, 24_500.0, 25_000.0]);
    let nearest = Nearest::of(&listed);
    let along = [
        24_010.0,
        24_900.0,
        24_075.0,
        24_075.01,
        24_350.0,
        24_750.0,
        24_750.01,
        24_150.0,
        25_250.0,
        25_250.01,
        24_024.99,
        23_974.99,
        f64::NAN,
        24_600.0,
        23_975.0,
    ];
    let mut held = 0;
    let found = along.map(|index| nearest.near(&mut held, index));
    assert_eq!(
        found.map(f64::to_bits),
        along.map(|index| searched(&listed, index))
    );
    let named = found.map(|strike| if strike.is_nan() { 0 } else { strike as i64 });
    let expected = [
        24_000, 25_000, 24_050, 24_100, 24_200, 24_500, 25_000, 24_100, 25_000, 0, 24_000, 0, 0,
        24_500, 24_000,
    ];
    assert_eq!(named, expected);
}

#[test]
fn over_a_whole_day_of_two_thousand_paths_every_price_is_that_of_the_whole_search() {
    for days_left in [0, 1] {
        let Play { world, today } = play(days_left);
        let (known, behind) = (world.known(&today, 31), world.behind(today.day, WHOLE));
        let dice = Dice {
            paths: 2_000,
            ..DICE
        };
        let drawn = paths(&known, &behind, &RULE, dice).unwrap();
        let pricer = Pricer::new(&known, &behind, &drawn, &RULE).unwrap();
        let bits = |values: &[f32]| {
            values
                .iter()
                .map(|value| value.to_bits())
                .collect::<Vec<_>>()
        };
        let every = &known.prices().strikes;
        let kept = |at: &usize| !matches!(at % 7, 2 | 3 | 5);
        let uneven: Vec<f64> = (0..every.len()).filter(kept).map(|at| every[at]).collect();
        for listed in [every, &uneven] {
            let paise = in_paise(listed);
            let whole = pricer.each_sum([Side::Call, Side::Put], |_, stand| {
                nearest_listed(&paise, pricer.forward(stand)).unwrap_or(f64::NAN)
            });
            assert_eq!(whole.len(), 345 * 2_000);
            assert!(whole.iter().any(|value| !value.is_nan()));
            assert_eq!(bits(&pricer.rolling_straddle(listed)), bits(&whole));
        }
    }
}
