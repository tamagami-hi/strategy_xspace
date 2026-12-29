use super::tests::DICE;
use super::*;
use crate::whatif::behind::Form;
use crate::whatif::behind::tests::{MadeDay, RULE, World, left, made_day};
use crate::whatif::judging::{EVERY_DAY, LIKE, PLAIN, VARIANTS, WHOLE};
use crate::whatif::like::tests::a_market_that_wakes;
use crate::whatif::made::weekdays;
use crate::whatif::walk::tests::Bell;
use time::macros::date;

const FROM: usize = 60;

fn today() -> MadeDay {
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let day = left(dates[140], dates[141], 1);
    made_day(day, &mut Bell::new(5), (1.0, 0.0, 0.0))
}

fn at(world: &World, at: usize, form: Form) -> (Behind, Paths) {
    let today = today();
    let behind = world.behind(today.day, form);
    let paths = paths(&world.known(&today, at), &behind, &RULE, DICE).unwrap();
    (behind, paths)
}

fn logs(paths: &Paths, path: usize) -> Vec<f64> {
    let levels = paths.spots().path(path).into_iter();
    levels.map(|level| f64::from(level).ln()).collect()
}

fn sizes(paths: &Paths) -> f64 {
    let of = |path: usize| {
        let logs = logs(paths, path);
        let squares = logs.windows(2).map(|two| (two[1] - two[0]).powi(2));
        squares.sum::<f64>().ln() / 2.0
    };
    let sizes: Vec<f64> = (0..paths.count).map(of).collect();
    let mean = sizes.iter().sum::<f64>() / sizes.len() as f64;
    let squares = sizes.iter().map(|size| (size - mean).powi(2));
    (squares.sum::<f64>() / sizes.len() as f64).sqrt()
}

#[test]
fn the_index_comes_from_any_past_day_and_the_smile_from_one_with_the_same_time_left() {
    let world = a_market_that_wakes(FROM);
    let (behind, drawn) = at(&world, FROM, EVERY_DAY);
    let (alike, every) = (behind.alike(), behind.lenders(drawn.runs[0].run));
    assert_eq!((alike.len(), every.len()), (65, 130));
    let mut others = 0;
    for run in &drawn.runs {
        assert_eq!((run.days, run.smile_days), (130, 65));
        let (from, to) = (run.run.from, run.run.to);
        for path in 0..DICE.paths {
            let day = &world.days[run.taken[path] as usize];
            others += usize::from(day.day.days_left == 3);
            let ours = logs(&drawn, path);
            let step = |logs: &[f64], at: usize| logs[at] - logs[at - 1];
            let times = |at: usize| step(&ours, at - FROM) / step(&day.logs, at);
            let largest = (from + 1..=to).max_by(|a, b| {
                let size = |at: &usize| step(&day.logs, *at).abs();
                size(a).total_cmp(&size(b))
            });
            let size = times(largest.unwrap());
            let off = |at: usize| step(&ours, at - FROM) - size * step(&day.logs, at);
            assert!((from + 1..=to).all(|at| off(at).abs() < 1e-6), "{path}");
            let smile = behind.walk(&alike[run.smiles[path] as usize]).date;
            let mut days = world.days.iter();
            let held = days.find(|day| day.day.date == smile).unwrap();
            assert_eq!(held.day.days_left, 1);
        }
    }
    let share = others as f64 / (DICE.paths * drawn.runs.len()) as f64;
    assert!((0.45..0.55).contains(&share), "{share}");
    let (_, plain) = at(&world, FROM, PLAIN);
    assert_eq!((plain.runs[0].days, plain.runs[0].smile_days), (65, 65));
    assert!(plain.runs.iter().all(|run| run.taken == run.smiles));
}

#[test]
fn a_whole_day_lends_all_its_minutes_and_paths_of_one_kept_day_are_as_unlike_as_days_are() {
    let world = a_market_that_wakes(FROM);
    let spread = |form: Form| sizes(&at(&world, FROM, form).1);
    let (_, whole) = at(&world, FROM, WHOLE);
    let [first, rest @ ..] = &whole.runs[..] else {
        panic!("nothing was drawn");
    };
    assert_eq!(rest.len(), 3);
    assert!(rest.iter().all(|run| run.taken == first.taken));
    assert!(rest.iter().all(|run| run.smiles == first.smiles));
    let [mixed, whole, like] = [EVERY_DAY, WHOLE, LIKE].map(spread);
    assert!((0.4..0.6).contains(&whole), "{whole}");
    assert!(mixed < 0.6 * whole, "{mixed} {whole}");
    assert!(like > 0.8 * whole, "{like} {whole}");
}

#[test]
fn where_all_days_are_equally_lively_no_form_makes_them_differ() {
    let mut world = a_market_that_wakes(FROM);
    let mut bell = Bell::new(41);
    for day in &mut world.days {
        *day = made_day(day.day, &mut bell, (1.0, 0.0, 0.1));
    }
    for form in VARIANTS {
        let spread = sizes(&at(&world, FROM, form).1);
        assert!((0.02..0.09).contains(&spread), "{form:?}: {spread}");
    }
}

#[test]
fn a_minute_later_a_path_goes_on_with_nearly_the_same_days_in_every_form() {
    let world = a_market_that_wakes(FROM);
    for form in VARIANTS {
        let (_, before) = at(&world, 100, form);
        let (_, after) = at(&world, 101, form);
        for (one, other) in before.runs.iter().zip(&after.runs) {
            for (one, other) in [(&one.taken, &other.taken), (&one.smiles, &other.smiles)] {
                let same = one.iter().zip(other).filter(|(one, other)| one == other);
                let same = same.count();
                let least = if form.like { 0.6 } else { 0.9 };
                assert!(same as f64 > least * DICE.paths as f64, "{form:?}: {same}");
            }
        }
    }
}

#[test]
fn set_on_a_later_minute_a_path_keeps_both_its_days() {
    let world = a_market_that_wakes(FROM);
    let today = today();
    for form in [WHOLE, LIKE] {
        let (behind, kept) = at(&world, FROM, form);
        let known = world.known(&today, 130);
        let wanted = [11, 90];
        let found = onward(&known, &behind, &RULE, (&kept, &wanted, 1)).unwrap();
        for run in &found.runs {
            let mut runs = kept.runs.iter();
            let then = runs.find(|then| then.run.to == run.run.to).unwrap();
            assert_eq!(run.taken, wanted.map(|path| then.taken[path]));
            assert_eq!(run.smiles, wanted.map(|path| then.smiles[path]));
        }
    }
}
