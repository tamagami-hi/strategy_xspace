use super::tests::{Play, play};
use super::*;
use crate::whatif::along::tests::OneRule;
use crate::whatif::behind::tests::{REMEMBERS, RULE};
use crate::whatif::form::Shape;
use crate::whatif::paths::{Dice, paths};
use crate::whatif::picture::at_the_money;
use crate::whatif::steps::Steps;

const DICE: Dice = Dice {
    seed: 8,
    paths: 9,
    least_past_days: 1,
};
const HOUR: u64 = 60 * MINUTE;
const UNBENT: OneRule = OneRule {
    shape: Shape::Slope,
    bent: false,
};

fn of(side: Side, strike: f64) -> Contract {
    Contract { side, strike }
}

fn on(days_left: usize, dialled: &OneRule, test: impl Fn(&Pricer<'_>, &Behind, &Known)) {
    let Play { world, today } = play(days_left);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let paths = paths(&known, &behind, dialled, DICE).unwrap();
    let pricer = Pricer::new(&known, &behind, &paths, dialled).unwrap();
    test(&pricer, &behind, &known);
}

#[test]
fn at_the_start_time_takes_on_a_line_what_it_takes_from_the_chain() {
    for dialled in [&RULE, &UNBENT] {
        on(1, dialled, |pricer, behind, known| {
            let steps = Steps {
                known,
                behind,
                dialled,
            };
            let night = behind.settles() - 100 * MINUTE;
            for second in [known.second() + HOUR, night] {
                for contract in [of(Side::Call, 25_100.0), of(Side::Put, 24_900.0)] {
                    let real = steps.takes(contract, second).unwrap();
                    let found = pricer.takes(behind, (contract, second), (4, 0)).unwrap();
                    assert!((found - real).abs() < 0.01, "{found} {real}");
                    assert!(found > 0.5, "{found}");
                }
            }
        });
    }
}

#[test]
fn later_on_a_line_time_takes_from_what_the_line_holds_there() {
    on(1, &UNBENT, |pricer, behind, known| {
        for (path, minute) in [(2, 40), (7, 200), (5, 255)] {
            for contract in [of(Side::Call, 25_050.0), of(Side::Put, 24_950.0)] {
                let second = known.second() + minute as u64 * MINUTE + HOUR;
                let at = (path, minute);
                let found = pricer.takes(behind, (contract, second), at).unwrap();
                let stands = [pricer.path_at(path, minute)];
                let [now, then] =
                    [minute, minute + 60].map(|minute| pricer.each(contract, minute, &stands)[0]);
                assert!((found - (now - then)).abs() < 0.01, "{found} {now} {then}");
            }
        }
    });
}

#[test]
fn time_takes_nothing_backwards_nor_past_the_settlement_nor_after_a_halt() {
    let contract = of(Side::Put, 25_000.0);
    on(0, &RULE, |pricer, behind, known| {
        let at = |second| pricer.takes(behind, (contract, second), (3, 30));
        let now = known.second() + 30 * MINUTE;
        assert_eq!([at(now), at(now - MINUTE)], [None; 2]);
        assert_eq!(at(behind.settles() + MINUTE), None);
        assert!(at(behind.settles()).is_some());
    });
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let mut columns = [25_000.0, 0.008, 1.0].map(|value| vec![value; 316]);
    columns[0][40..].fill(f32::NAN);
    let paths = Paths::of(60, 1, columns);
    let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
    let ends = known.second() + 200 * MINUTE;
    let is_some = |minute| {
        pricer
            .takes(&behind, (contract, ends), (0, minute))
            .is_some()
    };
    assert_eq!([39, 40].map(is_some), [true, false]);
}

#[test]
fn a_strike_leaves_the_smile_as_the_time_runs_out_and_the_nearer_one_later() {
    let Play { world, today } = play(0);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let spot = known.moment().index as f32;
    let blank = vec![1.0; 316 * 2];
    let paths = Paths::of(60, 2, [vec![spot; 316 * 2], blank.clone(), blank]);
    let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
    let points = &known.cut().points;
    let (first, last) = (points[0].x, points[points.len() - 1].x);
    let forward = known.cut().forward;
    let left = |minute: usize| behind.left(60 + minute).sqrt();
    let strike = |x: f64, minute: usize| forward * (x * left(minute)).exp();
    for (strike, minute) in [(strike(first, 100), 100), (strike(last, 200), 200)] {
        let out = strike * (strike / forward).powf(1e-6);
        assert_eq!(pricer.beyond_from(out), Some(minute));
    }
    assert_eq!(pricer.beyond_from(strike(1.5 * first, 0)), Some(0));
    assert_eq!(pricer.beyond_from(f64::from(spot)), None);
    for (levels, found) in [
        (vec![spot, 1.3 * spot], Some(0)),
        (vec![spot, spot, 1.3 * spot], None),
    ] {
        let (count, blank) = (levels.len(), vec![1.0; 316 * levels.len()]);
        let paths = Paths::of(60, count, [levels.repeat(316), blank.clone(), blank]);
        let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
        assert_eq!(pricer.beyond_from(f64::from(spot)), found);
    }
}

#[test]
fn time_is_taken_from_the_straddle_on_every_path_and_at_every_minute() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let drawn = paths(&known, &behind, &RULE, DICE).unwrap();
    let (count, minutes) = (drawn.count, drawn.minutes());
    let still = |of: &[f32]| of.repeat(minutes);
    let still = [drawn.spot(0), drawn.height(0), drawn.grown(0)].map(still);
    let still = Paths::of(drawn.from, count, still);
    let pricer = Pricer::new(&known, &behind, &still, &RULE).unwrap();
    let strike = at_the_money(&known).unwrap();
    let legs = [Side::Call, Side::Put].map(|side| pricer.contract(Contract { side, strike }));
    let straddle = |path: usize| {
        let [call, put] = legs.each_ref().map(|leg| leg.columns().path(path));
        let both = call.into_iter().zip(put);
        both.map(|(call, put)| call + put).collect::<Vec<f32>>()
    };
    for path in 0..count {
        let straddle = straddle(path);
        assert_eq!(straddle.len(), minutes);
        assert!(straddle.windows(2).all(|two| two[1] < two[0]), "{path}");
    }
}
