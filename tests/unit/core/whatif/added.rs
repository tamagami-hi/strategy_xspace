use super::day_tests::day;
use super::*;
use crate::whatif::behind::Run;
use crate::whatif::behind::tests::{MadeDay, REMEMBERS, RULE, World};
use crate::whatif::form::Way;
use crate::whatif::paths::{Dice, paths};
use crate::whatif::price::tests::{Play, play};

const COUNT: usize = 200;
const DICE: Dice = Dice {
    seed: 8,
    paths: COUNT,
    least_past_days: 1,
};

pub(super) fn on(world: &World, today: &MadeDay, from: usize, test: impl FnOnce(&Adds<'_>)) {
    let (known, behind) = (world.known(today, from), world.behind(today.day, REMEMBERS));
    let paths = paths(&known, &behind, &RULE, DICE).unwrap();
    test(&Adds {
        known: &known,
        behind: &behind,
        dialled: &RULE,
        paths: &paths,
    });
}

fn at(from: usize, test: impl FnOnce(&Adds<'_>)) {
    let Play { world, today } = play(1);
    on(&world, &today, from, test);
}

fn target(adds: &Adds<'_>, level: f64, minute: u64) -> Result<Added, NoLine> {
    let second = adds.known.second() + minute * MINUTE;
    adds.line(Wanted::Target { level, second })
}

pub(super) fn logs(levels: &[f32]) -> Vec<f64> {
    levels.iter().map(|level| f64::from(*level).ln()).collect()
}

fn steps(levels: &[f32]) -> Vec<f64> {
    logs(levels).windows(2).map(|two| two[1] - two[0]).collect()
}

fn level_of(adds: &Adds<'_>, place: usize, minute: usize) -> (usize, f64) {
    let there = adds.paths.spot(minute);
    let mut sorted = there.to_vec();
    sorted.sort_by(f32::total_cmp);
    let first = there.iter().position(|level| *level == sorted[place]);
    (first.unwrap(), f64::from(sorted[place]))
}

#[test]
fn an_ordinary_day_is_the_path_that_closes_at_its_tenth() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let count = 2_000;
    let close = |path: usize| 24_000.0 + (path * 7 % count) as f32;
    let mut spots = vec![known.moment().index as f32; count];
    spots.extend((0..count).map(close));
    let ones = vec![1.0; 2 * count];
    let of = |spots: Vec<f32>| {
        let paths = Paths::of(60, count, [spots, ones.clone(), ones.clone()]);
        let adds = Adds {
            known: &known,
            behind: &behind,
            dialled: &RULE,
            paths: &paths,
        };
        [1, 3, 5, 7, 9].map(|tenth| {
            let kind = Ordinary::of(tenth).unwrap();
            let added = adds.line(Wanted::Ordinary(kind)).unwrap();
            assert_eq!((added.line.count, added.reached_by), (1, None));
            added.line.spot(1)[0]
        })
    };
    let places = [199.0, 599.0, 999.0, 1_399.0, 1_799.0];
    assert_eq!(of(spots.clone()), places.map(|place| 24_000.0 + place));
    let halted = (0..count).find(|path| close(*path) == 25_999.0).unwrap();
    spots[count + halted] = f32::NAN;
    spots[halted] = 22_000.0;
    assert_eq!(of(spots), places.map(|place| 24_000.0 + place - 1.0));
    assert_eq!([0, 2, 10].map(Ordinary::of), [None; 3]);
}

#[test]
fn a_target_on_a_path_is_that_path_with_its_own_volatility() {
    for (from, minute, place) in [(60, 90, 40), (47, 300, 150), (130, 20, 99)] {
        at(from, |adds| {
            let (path, level) = level_of(adds, place, minute);
            let added = target(adds, level, minute as u64).unwrap();
            let drawn = adds.paths.only(&[path]);
            for at in 0..drawn.minutes() {
                let same = |found: &[f32], drawn: &[f32]| {
                    let off = (found[0] / drawn[0] - 1.0).abs();
                    assert!(off < 2e-5, "{from} {at}: {found:?} {drawn:?}");
                };
                same(added.line.spot(at), drawn.spot(at));
                same(added.line.height(at), drawn.height(at));
                same(added.line.grown(at), drawn.grown(at));
            }
            let there = adds
                .paths
                .spot(minute)
                .iter()
                .map(|level| f64::from(*level));
            let beyond = match level < adds.known.moment().index {
                true => there.filter(|there| *there <= level).count(),
                false => there.filter(|there| *there >= level).count(),
            };
            assert!(beyond > 0 && beyond < COUNT);
            assert_eq!(added.reached_by, Some(beyond));
        });
    }
}

#[test]
fn a_bend_arrives_leaves_the_start_and_is_spread_by_the_clock_so_the_zigzag_stays() {
    at(130, |adds| {
        let goal = 73;
        let start = adds.known.moment().index;
        let level = start * 1.04;
        let (path, stood) = level_of(adds, COUNT - 1, goal);
        let added = target(adds, level, goal as u64).unwrap();
        assert_eq!(added.reached_by, Some(0));
        assert!(added.is_pushed(COUNT));
        let line = added.line.spots().path(0);
        assert!((f64::from(line[0]) - start).abs() < 0.002);
        assert!((f64::from(line[goal]) - level).abs() < 0.01);
        let missing = (level / stood).ln();
        let whole = adds.behind.between(130, 130 + goal);
        let drawn = steps(&adds.paths.spots().path(path));
        for (minute, (bent, drawn)) in steps(&line).iter().zip(drawn).enumerate() {
            let weight = match minute < goal {
                true => adds.behind.between(130 + minute, 131 + minute) / whole,
                false => 0.0,
            };
            let off = bent - drawn - missing * weight;
            assert!(off.abs() < 4e-7, "{minute}: {off}");
        }
    });
}

#[test]
fn volatility_answers_the_whole_move_by_the_rule_and_keeps_the_path_s_own_part() {
    at(130, |adds| {
        let (path, _) = level_of(adds, 0, 100);
        let start = adds.known.moment().index;
        let added = target(adds, start * 0.96, 100).unwrap();
        let run = Run { from: 130, to: 240 };
        let vix = adds.known.evening().vix;
        let told = adds.behind.told(run, &RULE, vix).unwrap();
        let cut = adds.known.cut();
        for minute in [1, 40, 100, 110] {
            let by_the_rule = |levels: &[f32]| {
                let moved = (f64::from(levels[minute]) / start).ln();
                let told = &told[minute - 1][Way::of(0.0, moved) as usize];
                told.height(cut.height, cut.tilt, moved)
            };
            let drawn = adds.paths.spots().path(path);
            let own = f64::from(adds.paths.height(minute)[path]) / by_the_rule(&drawn);
            let expected = by_the_rule(&added.line.spots().path(0)) * own;
            let found = f64::from(added.line.height(minute)[0]);
            assert!(
                (found / expected - 1.0).abs() < 1e-4,
                "{minute}: {found} {expected}"
            );
        }
        let end = f64::from(added.line.height(100)[0]);
        assert!(end > 1.02 * f64::from(adds.paths.height(100)[path]));
    });
}

#[test]
fn a_move_by_the_close_bends_the_path_that_closes_furthest_that_way() {
    at(60, |adds| {
        let close = adds.paths.minutes() - 1;
        let start = adds.known.moment().index;
        for (percent, place) in [(-5.0, 0), (5.0, COUNT - 1)] {
            let added = adds.line(Wanted::Move { percent }).unwrap();
            let line = added.line.spots().path(0);
            let wanted = start * (1.0 + percent / 100.0);
            assert!((f64::from(line[close]) - wanted).abs() < 0.01);
            assert_eq!(added.reached_by, Some(0));
            let (path, _) = level_of(adds, place, close);
            let drawn = steps(&adds.paths.spots().path(path));
            let bent = steps(&line);
            let off = bent.iter().zip(&drawn).map(|(bent, drawn)| bent - drawn);
            let (least, most) = off.fold((f64::MAX, f64::MIN), |held, off| {
                (held.0.min(off), held.1.max(off))
            });
            assert!(most - least < 1e-6, "{percent}: {least} {most}");
        }
    });
}

#[test]
fn under_one_in_a_hundred_of_the_paths_a_line_is_pushed() {
    at(60, |adds| {
        let line = adds.paths.only(&[0]);
        let of = |reached_by| Added {
            line: line.clone(),
            reached_by,
        };
        let pushed = [Some(19), Some(20), None].map(|reached| of(reached).is_pushed(2_000));
        assert_eq!(pushed, [true, false, false]);
    });
}

#[test]
fn what_the_exchange_would_halt_first_is_refused_and_not_pushed_there() {
    let refused = |found: Result<Added, NoLine>| found.err().map(NoLine::name);
    let out = Some("line_out_of_reach");
    at(60, |adds| {
        let start = adds.known.moment().index;
        assert_eq!(refused(adds.line(Wanted::Move { percent: -14.0 })), out);
        assert_eq!(refused(adds.line(Wanted::Move { percent: -8.0 })), None);
        assert_eq!(refused(target(adds, start * 0.88, 1)), out);
        for level in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            assert_eq!(refused(target(adds, level, 30)), out);
        }
        assert_eq!(refused(target(adds, start, 0)), out);
        assert_eq!(refused(target(adds, start, 316)), out);
        assert_eq!(refused(target(adds, start, 315)), None);
        let second = adds.known.second();
        for second in [second - MINUTE, second + 90] {
            assert_eq!(
                refused(adds.line(Wanted::Target {
                    level: start,
                    second
                })),
                out
            );
        }
    });
    at(330, |adds| {
        let added = adds.line(Wanted::Move { percent: -14.0 }).unwrap();
        assert!(
            added
                .line
                .spots()
                .path(0)
                .iter()
                .all(|level| !level.is_nan())
        );
        assert_eq!(refused(adds.line(Wanted::Move { percent: -16.0 })), out);
    });
}

#[test]
fn a_goal_no_path_lives_to_is_refused_and_an_ended_path_is_never_bent() {
    at(60, |adds| {
        let minutes = adds.paths.minutes();
        let start = adds.known.moment().index as f32;
        let mut spots = vec![start; 2 * minutes];
        spots[2 * 50..].fill(f32::NAN);
        let ones = vec![1.0; spots.len()];
        let refused = |spots: &Vec<f32>| {
            let mut paths = Paths::of(60, 2, [spots.clone(), ones.clone(), ones.clone()]);
            paths.runs.clone_from(&adds.paths.runs);
            let adds = Adds {
                paths: &paths,
                ..*adds
            };
            target(&adds, 25_100.0, 80).map(|added| added.line.spot(80)[0])
        };
        assert_eq!(refused(&spots), Err(NoLine::OutOfReach));
        for minute in 50..minutes {
            spots[2 * minute + 1] = start - 300.0;
        }
        assert!((refused(&spots).unwrap() - 25_100.0).abs() < 0.01);
    });
}

#[test]
fn what_came_after_the_minute_changes_no_added_line() {
    let Play { world, today } = play(1);
    let date = world.days[21].day.date;
    let of = |today: &MadeDay| {
        let mut told = Vec::new();
        on(&world, today, 60, |adds| {
            let start = adds.known.moment().index;
            told.push(target(adds, start * 1.01, 100).unwrap());
            for wanted in [
                Wanted::Ordinary(Ordinary::FallsClearly),
                Wanted::Move { percent: -3.0 },
                day(date, true, true),
            ] {
                told.push(adds.line(wanted).unwrap());
            }
        });
        told.into_iter()
            .map(|added| (format!("{:?}", added.line), added.reached_by))
            .collect::<Vec<_>>()
    };
    let other_from = |minute: usize| {
        let mut other = today.clone();
        for at in minute..=375 {
            other.logs[at] += 0.003;
            other.heights[at] *= 1.4;
        }
        other
    };
    assert_eq!(of(&other_from(61)), of(&today));
    assert_ne!(of(&other_from(60)), of(&today));
}
