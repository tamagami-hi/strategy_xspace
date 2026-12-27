use super::*;
use crate::archive::chain::columns::Side;
use crate::greeks::black76;
use crate::whatif::behind::tests::{REMEMBERS, RULE};
use crate::whatif::fades::TILT;
use crate::whatif::fades::tests::wandering_behind;
use crate::whatif::paths::{Dice, paths};
use crate::whatif::price::tests::{Play, play};
use crate::whatif::spot::MINUTE;

const DICE: Dice = Dice {
    seed: 8,
    paths: 9,
    least_past_days: 1,
};
const AS_IT_IS: (usize, usize) = (1, 5);

fn near(found: Option<f64>, expected: f64) {
    let found = found.unwrap();
    assert!((found - expected).abs() < 0.02, "{found} for {expected}");
}

fn put(strike: f64) -> Contract {
    Contract {
        side: Side::Put,
        strike,
    }
}

#[test]
fn every_cell_is_the_formula_with_the_index_and_the_whole_smile_moved() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let (cut, now) = (known.cut(), known.moment());
    let (first, last) = (cut.points[0].x, cut.points[cut.points.len() - 1].x);
    for side in [Side::Call, Side::Put] {
        for strike in [24_700.0, 25_000.0, 25_250.0] {
            let table = on_the_day(&known, &behind, &RULE, Contract { side, strike }).unwrap();
            for (row, times) in table.iter().zip([0.8, 1.0, 1.25, 1.5, 2.0]) {
                let moves = [-8.0, -5.0, -3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 5.0, 8.0];
                for (cell, percent) in row.iter().zip(moves) {
                    let forward = cut.forward * (1.0 + percent / 100.0);
                    let x = (strike / forward).ln() / now.tau.sqrt();
                    let sigma = times * cut.at(x.clamp(first, last)).unwrap();
                    let yearly = sigma * (now.tau / now.years).sqrt();
                    let price = black76(side, forward, strike, now.years, now.rate, yearly);
                    near(cell.price, price.unwrap().price);
                    let beyond = x < first || x > last;
                    assert_eq!(cell.beyond, beyond, "{strike} {percent}");
                }
            }
            let real = known.prices().price(side, strike).unwrap();
            near(table[AS_IT_IS.0][AS_IT_IS.1].price, real);
        }
    }
}

#[test]
fn on_a_line_the_table_stands_at_that_line_s_minute() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let paths = paths(&known, &behind, &RULE, DICE).unwrap();
    let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
    let priced = pricer.contract(put(25_000.0));
    let no_more = |a: &Cell, b: &Cell| a.price.unwrap() <= b.price.unwrap() + 1e-6;
    for (path, minute) in [(2, 0), (4, 77), (8, 315)] {
        let table = on_a_line(&pricer, put(25_000.0), (path, minute)).unwrap();
        let cell = table[AS_IT_IS.0][AS_IT_IS.1];
        near(cell.price, f64::from(priced.columns().at(minute)[path]));
        assert_eq!(cell.beyond, priced.beyond);
        for row in &table {
            assert!(row.windows(2).all(|two| no_more(&two[1], &two[0])));
        }
        for (calm, wild) in table.iter().zip(&table[1..]) {
            let mut two = calm.iter().zip(wild);
            assert!(two.all(|(calm, wild)| no_more(calm, wild)));
        }
    }
}

#[test]
fn a_smile_whose_tilt_and_bend_have_wandered_is_multiplied_whole() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), wandering_behind(&world, &today));
    let paths = paths(&known, &behind, &RULE, DICE).unwrap();
    let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
    let minute = 200;
    let leans = |path: &usize| paths.small(*path, minute)[TILT].abs();
    let most = (0..DICE.paths).max_by(|a, b| leans(a).total_cmp(&leans(b)));
    let path = most.unwrap();
    assert!(leans(&path) > 0.01, "{}", leans(&path));
    let now = pricer.moment(path, minute).unwrap();
    for strike in [24_700.0, 25_250.0] {
        let table = on_a_line(&pricer, put(strike), (path, minute)).unwrap();
        for (row, times) in table.iter().zip(VOLATILITY_TIMES) {
            for (cell, percent) in row.iter().zip(INDEX_PERCENT) {
                let goes = 1.0 + percent / PERCENT;
                let forward = now.index * goes * pricer.carried(path, minute);
                let sigma = times * pricer.sigma(strike / goes, path, minute).unwrap();
                let yearly = sigma * (now.tau / now.years).sqrt();
                let price = black76(Side::Put, forward, strike, now.years, now.rate, yearly);
                near(cell.price, price.unwrap().price);
            }
        }
    }
}

#[test]
fn inside_the_average_the_index_moves_for_the_share_still_open() {
    let Play { world, today } = play(0);
    let (known, behind) = (world.known(&today, 330), world.behind(today.day, REMEMBERS));
    let paths = paths(&known, &behind, &RULE, DICE).unwrap();
    let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
    let at = |minute: usize| f64::from(paths.spot(minute)[3]);
    let mean = (16..=25).map(at).sum::<f64>() / 10.0;
    let table = on_a_line(&pricer, put(27_500.0), (3, 25)).unwrap();
    let years = behind.years(known.second() + 25 * MINUTE);
    let discount = (-known.moment().rate * years).exp();
    let falls = table[AS_IT_IS.0].iter().zip(INDEX_PERCENT);
    for (cell, percent) in falls.take(6) {
        let settles = mean / 3.0 + 2.0 / 3.0 * at(25) * (1.0 + percent / 100.0);
        near(cell.price, discount * (27_500.0 - settles));
    }
}

#[test]
fn a_line_that_has_halted_and_a_day_whose_average_has_begun_have_no_table() {
    let Play { world, today } = play(0);
    let behind = world.behind(today.day, REMEMBERS);
    let of = |at: usize| {
        let known = world.known(&today, at);
        let table = on_the_day(&known, &behind, &RULE, put(25_000.0));
        table.err().map(NotPriced::name)
    };
    assert_eq!(of(345), None);
    assert_eq!(of(346), Some("part_of_the_settlement_is_known"));
    let known = world.known(&today, 60);
    let mut ended = [25_000.0, 0.008, 1.0].map(|value| vec![value; 316]);
    ended[0][40..].fill(f32::NAN);
    let paths = Paths::of(60, 1, ended);
    let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
    let of = |minute: usize| {
        let table = on_a_line(&pricer, put(25_000.0), (0, minute));
        table.err().map(NotPriced::name)
    };
    assert_eq!((of(39), of(40)), (None, Some("halted")));
}
