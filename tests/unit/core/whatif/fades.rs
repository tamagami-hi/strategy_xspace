use super::*;
use crate::archive::chain::columns::Side;
use crate::greeks::black76;
use crate::whatif::behind::Behind;
use crate::whatif::behind::tests::{MadeDay, REMEMBERS, RULE, VIX, World};
use crate::whatif::between::rule_after;
use crate::whatif::form::{Group, Way};
use crate::whatif::growth::gone;
use crate::whatif::known::SmallSoFar;
use crate::whatif::past::Smile;
use crate::whatif::past_table::PastTable;
use crate::whatif::paths::{Dice, Paths, paths};
use crate::whatif::price::tests::{Play, play};
use crate::whatif::price::{Contract, LONGEST, Pricer, alone};
use crate::whatif::walk::tests::Bell;

const NONE: f64 = f64::NAN;
const MARKS: usize = 76;

fn near(found: f64, expected: f64, within: f64) {
    assert!((found - expected).abs() <= within, "{found} for {expected}");
}

fn gaps(values: &[f64]) -> Stood {
    let known = |value: f64| (!value.is_nan()).then_some(value);
    Stood::of(values.iter().map(|gap| [known(*gap), None, None]).collect())
}

fn wandering(bell: &mut Bell, half: f64, level: f64) -> Vec<f64> {
    let keeps = 0.5_f64.powf(5.0 / half);
    let mut stands = bell.drawn();
    let next = |_| {
        stands = keeps * stands + (1.0 - keeps * keeps).sqrt() * bell.drawn();
        level + stands
    };
    (0..MARKS).map(next).collect()
}

#[test]
fn a_stand_off_is_from_the_mean_so_far_and_a_missing_mark_holds_the_last_one() {
    let day = gaps(&[NONE, 2.0, 4.0, NONE, 9.0]);
    assert_eq!((day.at(0)[GAP], day.at(5)[GAP]), (2.0, 2.0));
    assert_eq!([12, 15, 18].map(|at| day.at(at)[GAP]), [4.0, 4.0, 7.0]);
    assert_eq!(day.at(400)[GAP], 9.0);
    assert_eq!(day.off(20, 10)[GAP], 9.0 - 3.0);
    assert_eq!(day.off(20, 3)[GAP], 9.0 - 2.0);
    assert_eq!(day.off(20, 20)[GAP], 9.0 - 5.0);
    assert_eq!(day.off(20, 10)[TILT], 0.0);
    assert!(day.is_never_read(BEND) && !day.is_never_read(GAP));
    assert_eq!(day.off_now([Some(7.0), None, Some(1.0)]), [2.0, 0.0, 0.0]);
    assert_eq!(day.off_now(UNREAD), [4.0, 0.0, 0.0]);
    assert_eq!(
        gaps(&[NONE]).off_now([Some(7.0), Some(1.0), Some(1.0)]),
        [0.0; SMALL]
    );
}

#[test]
fn the_time_in_which_a_stand_off_halves_is_found_again() {
    let mut bell = Bell::new(3);
    let mut found = |half: f64| {
        let mut of = |_| {
            let level = 40.0 * bell.drawn();
            gaps(&wandering(&mut bell, half, level))
        };
        let days: Vec<Stood> = (0..600).map(&mut of).collect();
        halves(days.iter())[GAP]
    };
    let [short, long] = [15.0, 60.0].map(&mut found);
    assert!((10.0..=20.0).contains(&short), "{short}");
    assert!((45.0..=150.0).contains(&long), "{long}");
    let mut walks = |_| {
        let mut stands = 0.0;
        let next = |_| {
            stands += bell.drawn();
            stands
        };
        gaps(&(0..MARKS).map(next).collect::<Vec<f64>>())
    };
    let days: Vec<Stood> = (0..600).map(&mut walks).collect();
    assert!(halves(days.iter())[GAP] > 500.0);
}

fn spread(values: &[f64]) -> f64 {
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let squares = values.iter().map(|value| (value - mean).powi(2));
    (squares.sum::<f64>() / values.len() as f64).sqrt()
}

fn drawn(days: &[Stood], halves: Small, bell: &mut Bell) -> Vec<Fades> {
    let each = days.iter().map(|today| {
        let mut fades = Fades::new(halves, today.off(60, 60));
        for (run, from) in (60..360).step_by(60).enumerate() {
            fades.add_run((from, from + 60, 60), days.iter().map(Some), 20);
            for path in 0..20 {
                let day = (bell.drawn().abs() * 1e6) as usize % days.len();
                fades.begin((run, path), day);
            }
        }
        fades
    });
    each.collect()
}

#[test]
fn what_comes_back_keeps_its_real_spread_and_added_run_by_run_it_does_not() {
    let mut bell = Bell::new(9);
    let mut of = |_| {
        let level = 5.0 * bell.drawn();
        gaps(&wandering(&mut bell, 20.0, level))
    };
    let days: Vec<Stood> = (0..150).map(&mut of).collect();
    let spreads = |halves: Small, bell: &mut Bell| {
        let drawn = drawn(&days, halves, bell);
        [15, 60, 120, 300].map(|after| {
            let real: Vec<f64> = days
                .iter()
                .map(|day| day.at(60 + after)[GAP] - day.at(60)[GAP])
                .collect();
            let of = |fades: &Fades| {
                (0..20)
                    .map(|path| fades.at(path, after)[GAP])
                    .collect::<Vec<f64>>()
            };
            let paths: Vec<f64> = drawn.iter().flat_map(of).collect();
            spread(&paths) / spread(&real)
        })
    };
    let made = halves(days.iter());
    for times in spreads(made, &mut bell) {
        assert!((0.85..=1.15).contains(&times), "{times}");
    }
    let [.., late] = spreads([1e12; SMALL], &mut bell);
    assert!(late > 1.5, "{late}");
}

#[test]
fn nothing_jumps_where_two_runs_meet_and_a_path_is_known_by_its_day() {
    let days = [
        gaps(&[NONE, 1.0, 3.0, 2.0, 6.0]),
        gaps(&[NONE, 9.0, 7.0, 8.0, 5.0]),
    ];
    let mut fades = Fades::new([10.0; SMALL], [4.0, 0.0, 0.0]);
    fades.add_run((5, 10, 5), days.iter().map(Some), 2);
    fades.add_run((10, 20, 5), [None, Some(&days[1])].into_iter(), 2);
    assert_eq!(fades.at(1, 0), [0.0; SMALL]);
    for path in 0..2 {
        assert_eq!(fades.begin((0, path), path), [0.0; SMALL]);
        let moved = fades.begin((1, path), 1);
        assert_eq!(moved, fades.at(path, 5));
    }
    let half = 0.5_f64.sqrt();
    near(fades.at(0, 5)[GAP], (3.0 - 1.0) + half * 4.0 - 4.0, 1e-6);
    let off = (3.0 - 1.0) + half * 4.0 - (7.0 - 8.0);
    near(fades.at(0, 10)[GAP], (8.0 - 8.0) + half * off - 4.0, 1e-6);
    let one = fades.only(&[1]);
    assert_eq!(one.at(0, 12), fades.at(1, 12));
    assert_ne!(one.at(0, 12), fades.at(0, 12));
    let turned = fades.only(&[1, 0]);
    assert_eq!(
        [0, 1].map(|path| turned.at(path, 12)),
        [1, 0].map(|path| fades.at(path, 12))
    );
    let left = 0.5_f64.powf(0.3);
    for (fades, day) in [(&fades, [0, 1]), (&turned, [1, 0])] {
        for path in 0..2 {
            let own = [1.2, -1.2][day[path]] + left * 4.0 - 4.0;
            near(fades.at(path, 3)[GAP], own, 1e-6);
        }
    }
}

const DICE: Dice = Dice {
    seed: 5,
    paths: 60,
    least_past_days: 1,
};

pub(crate) fn wandering_behind(world: &World, today: &MadeDay) -> Behind {
    behind(world, today, true)
}

fn behind(world: &World, today: &MadeDay, small: bool) -> Behind {
    let mut bell = Bell::new(4);
    let mut rows = Vec::new();
    for day in &world.days {
        let each = [40.0, 30.0, 60.0].map(|half| wandering(&mut bell, half, 0.0));
        for (minute, mut row) in world.rows(day).into_iter().enumerate() {
            let mark = minute / 5;
            row.gap = small.then(|| 0.001 * each[GAP][mark]);
            row.smile = row.smile.map(|smile| Smile {
                tilt: smile.tilt + if small { 0.01 * each[TILT][mark] } else { 0.0 },
                bend: small.then(|| 0.05 + 0.01 * each[BEND][mark]),
                ..smile
            });
            rows.push(row);
        }
    }
    let timed = world.timed(today.day);
    let table = PastTable::of(&rows);
    Behind::of((today.day, &timed), &table, &world.around(), &[], REMEMBERS).unwrap()
}

#[test]
fn the_index_stays_as_it_was_and_the_prices_follow_the_paths_own_small_moves() {
    let Play { world, today } = play(1);
    let known = world.known(&today, 60);
    let [with, without] = [true, false].map(|small| behind(&world, &today, small));
    let of = |behind: &Behind| paths(&known, behind, &RULE, DICE).unwrap();
    let (moves, stands) = (of(&with), of(&without));
    for minute in [0, 30, 200, 315] {
        assert_eq!(moves.spot(minute), stands.spot(minute));
        assert_eq!(moves.height(minute), stands.height(minute));
    }
    let at = |paths: &Paths, minute: usize| -> Vec<Small> {
        (0..DICE.paths)
            .map(|path| paths.small(path, minute))
            .collect()
    };
    assert!(at(&moves, 0).iter().all(|small| *small == [0.0; SMALL]));
    for of in [GAP, TILT, BEND] {
        let values: Vec<f64> = at(&moves, 200).iter().map(|small| small[of]).collect();
        near(
            spread(&values),
            [0.0013, 0.013, 0.013][of],
            [0.0006, 0.006, 0.006][of],
        );
    }
    let pricers = [(&with, &moves), (&without, &stands)]
        .map(|(behind, paths)| Pricer::new(&known, behind, paths, &RULE).unwrap());
    let (cut, minute) = (known.cut(), 45);
    let second = known.second() + minute as u64 * 60;
    let (tau, years) = (with.left(60 + minute), with.years(second));
    for (side, away) in [(Side::Call, 0.0), (Side::Call, 0.01), (Side::Put, -0.015)] {
        let strike = (cut.forward * (1.0 + away) / 50.0).round() * 50.0;
        let priced = pricers.each_ref();
        let priced = priced.map(|pricer| pricer.contract(Contract { side, strike }));
        assert_eq!(priced[0].columns().at(0), priced[1].columns().at(0));
        let price = |forward: f64, sigma: f64| {
            let yearly = sigma * (tau / years).sqrt();
            let priced = black76(side, forward, strike, years, cut.moment.rate, yearly);
            priced.unwrap().price
        };
        let mut seen = 0;
        for path in 0..DICE.paths {
            let [found, stood] = priced
                .each_ref()
                .map(|priced| f64::from(priced.columns().at(minute)[path]));
            let small = moves.small(path, minute);
            let height = f64::from(moves.height(minute)[path]);
            let before = f64::from(moves.spot(minute)[path]) * cut.forward / cut.moment.index;
            let forward = before * small[GAP].exp();
            let (mut low, mut high) = (height * 0.2, height * 6.0);
            for _ in 0..60 {
                let half = (low + high) / 2.0;
                match price(before, half) < stood {
                    true => low = half,
                    false => high = half,
                }
            }
            let place = |forward: f64| (strike / forward).ln() / tau.sqrt() / height;
            let (then, now) = (place(before), place(forward));
            if (then - now).abs() > 0.05 || now.abs() > 3.0 {
                continue;
            }
            let slight = small[TILT] * now.clamp(-2.0, 2.0) + small[BEND] * now.powi(2).min(1.0);
            let expected = price(forward, low + height * slight);
            near(found, expected, 0.35 + 0.02 * expected);
            seen += 1;
        }
        assert!(seen > 10, "{seen}");
    }
}

#[test]
fn what_cannot_be_read_after_three_on_an_expiry_day_does_not_stand_off() {
    let Play { world, today } = play(0);
    let behind = world.behind(today.day, REMEMBERS);
    let mut marks = vec![[Some(0.001), Some(0.1), Some(0.05)]; 73];
    marks[0] = UNREAD;
    let so_far = SmallSoFar {
        marks: marks.clone(),
        now: [Some(0.004), Some(0.7), Some(0.9)],
    };
    let at_three = behind.stands_off(&so_far, 345, None);
    near(at_three[TILT], 0.6, 1e-9);
    marks.push([None, Some(5.0), Some(5.0)]);
    let later = SmallSoFar { marks, ..so_far };
    let after = behind.stands_off(&later, 365, None);
    near(after[GAP], 0.003, 1e-9);
    near(after[TILT], 0.0, 1e-9);
    near(after[BEND], 0.0, 1e-9);
}

#[test]
fn the_bend_that_time_alone_brings_is_no_stand_off() {
    let Play { world, today } = play(0);
    let behind = world.behind(today.day, REMEMBERS);
    let rule = rule_after(LONGEST, &RULE, (Group::ExpiryDay, Way::Fall), (VIX, 0.0));
    let growth = alone(rule).unwrap().bend.unwrap();
    let usual = |at: usize| growth.one_move_away(gone(behind.left(at))) - 1.0;
    assert!(
        usual(300) > usual(60) + 0.01,
        "{} {}",
        usual(300),
        usual(60)
    );
    let mut marks: Vec<Read> = (0..=60)
        .map(|mark| [Some(0.0), Some(0.0), Some(0.02 + usual(mark * 5))])
        .collect();
    marks[0] = UNREAD;
    let now = marks[60];
    let so_far = SmallSoFar { marks, now };
    near(
        behind.stands_off(&so_far, 300, Some(&growth))[BEND],
        0.0,
        1e-9,
    );
    assert!(behind.stands_off(&so_far, 300, None)[BEND] > 0.005);
}
