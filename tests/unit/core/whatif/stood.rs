use super::*;
use crate::archive::chain::columns::Side;
use crate::whatif::behind::tests::{REMEMBERS, RULE};
use crate::whatif::paths::{Dice, paths};
use crate::whatif::price::tests::{Play, play};
use crate::whatif::steps::Steps;

const DICE: Dice = Dice {
    seed: 8,
    paths: 5,
    least_past_days: 1,
};
const A_STRIKE: f64 = 50.0;

fn close(found: f64, wanted: f64, by: f64) {
    assert!((found - wanted).abs() < by, "{found} for {wanted}");
}

#[test]
fn at_the_picture_s_minute_a_line_has_the_greeks_that_the_real_steps_have() {
    for (days_left, from) in [(1, 60), (0, 200)] {
        let Play { world, today } = play(days_left);
        let known = world.known(&today, from);
        let behind = world.behind(today.day, REMEMBERS);
        let paths = paths(&known, &behind, &RULE, DICE).unwrap();
        let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
        let steps = Steps {
            known: &known,
            behind: &behind,
            dialled: &RULE,
        };
        for side in [Side::Call, Side::Put] {
            for strike in [24_950.0, 25_000.0, 25_100.0] {
                let of = Contract { side, strike };
                let stood = Stood::on_a_line(&pricer, of, (3, 0)).unwrap();
                let (yearly, by_hand) = steps.by_the_formula(of).unwrap();
                let greeks = stood.greeks().unwrap();
                close(stood.yearly, yearly, 1e-5);
                close(greeks.delta, by_hand.delta, 1e-3);
                close(greeks.gamma, by_hand.gamma, 1e-5);
                close(
                    stood.by_a_point().unwrap(),
                    steps.by_a_point(of).unwrap(),
                    0.02,
                );
                for by in [A_STRIKE, -A_STRIKE] {
                    let held = steps.moved(of, by).held.unwrap();
                    close(stood.moved(by).unwrap(), held, 0.02);
                }
            }
        }
    }
}

#[test]
fn later_on_a_line_the_price_is_the_pricer_s_own() {
    for (days_left, from, minute) in [(1, 60, 120), (0, 300, 60)] {
        let Play { world, today } = play(days_left);
        let known = world.known(&today, from);
        let behind = world.behind(today.day, REMEMBERS);
        let paths = paths(&known, &behind, &RULE, DICE).unwrap();
        let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
        for side in [Side::Call, Side::Put] {
            let of = Contract {
                side,
                strike: 25_000.0,
            };
            for path in 0..DICE.paths {
                let Some(stood) = Stood::on_a_line(&pricer, of, (path, minute)) else {
                    assert!(days_left == 0, "{path}");
                    continue;
                };
                let price = pricer.each(of, minute, &[pricer.path_at(path, minute)])[0];
                close(stood.greeks().unwrap().price, price, 0.01);
            }
        }
    }
}
