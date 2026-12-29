use super::tests::DICE;
use super::*;
use crate::whatif::behind::Form;
use crate::whatif::behind::tests::{MadeDay, RULE, World, left, made_day};
use crate::whatif::judging::{WHOLE, WITH_A_LIKE_SMILE};
use crate::whatif::like::tests::a_market_that_wakes;
use crate::whatif::made::weekdays;
use crate::whatif::walk::tests::Bell;
use time::macros::date;

const FROM: usize = 60;
const ANSWERS: f64 = 6.0;

fn a_market_whose_volatility_rises_with_the_index() -> World {
    let mut world = a_market_that_wakes(FROM);
    for day in &mut world.days {
        let stood = day.logs[FROM];
        for (height, log) in day.heights.iter_mut().zip(&day.logs) {
            *height *= (ANSWERS * (log - stood)).exp();
        }
    }
    world
}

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

fn together(pairs: &[(f64, f64)]) -> f64 {
    let count = pairs.len() as f64;
    let mean = |of: fn(&(f64, f64)) -> f64| pairs.iter().map(of).sum::<f64>() / count;
    let (x, y) = (mean(|pair| pair.0), mean(|pair| pair.1));
    let sum = |of: &dyn Fn(f64, f64) -> f64| -> f64 {
        pairs.iter().map(|pair| of(pair.0 - x, pair.1 - y)).sum()
    };
    let (both, one, other) = (sum(&|x, y| x * y), sum(&|x, _| x * x), sum(&|_, y| y * y));
    both / (one * other).sqrt()
}

fn own_against_the_index(world: &World, form: Form) -> f64 {
    let (behind, drawn) = at(world, FROM, form);
    let run = &drawn.runs[1];
    let ends = [run.run.from, run.run.to].map(|at| drawn.spot(at - FROM));
    let of = |path: usize| {
        let then = &behind.alike()[run.smiles[path] as usize];
        let lent = behind.lent(then, run.run, FROM, &RULE).unwrap();
        let moved = f64::from(ends[1][path] / ends[0][path]).ln();
        (moved, f64::from(*lent.own.last().unwrap()).ln())
    };
    together(&(0..drawn.count).map(of).collect::<Vec<(f64, f64)>>())
}

#[test]
fn volatility_s_own_part_goes_with_the_path_s_moves_when_its_day_is_chosen_by_them() {
    let world = a_market_whose_volatility_rises_with_the_index();
    for like in WITH_A_LIKE_SMILE {
        let form = Form {
            like_smile: false,
            ..like
        };
        let of = |form: Form| own_against_the_index(&world, form);
        let (apart, together) = (of(form), of(like));
        assert!(
            apart.abs() < 0.3 && together > 0.6,
            "{form:?}: {apart} {together}"
        );
    }
}

#[test]
fn the_index_keeps_its_days_and_a_run_s_smile_comes_from_a_day_that_went_as_it_did() {
    let world = a_market_that_wakes(FROM);
    let [like, _] = WITH_A_LIKE_SMILE;
    let ((_, before), (behind, after)) = (at(&world, FROM, WHOLE), at(&world, FROM, like));
    let last = before.minutes() - 1;
    assert_eq!(before.spot(last), after.spot(last));
    for (before, run) in before.runs.iter().zip(&after.runs) {
        assert_eq!(before.taken, run.taken);
        let (from, to) = (run.run.from, run.run.to);
        let lenders = [behind.lenders(run.run), behind.alike()];
        let went = |lenders: &[Then], day: u32| {
            let lent = behind.lent(&lenders[day as usize], run.run, FROM, &RULE);
            let (walk, size) = (behind.walk(&lenders[day as usize]), lent.unwrap().size);
            (walk.logs()[to] - walk.logs()[from]) / behind.usual(size, (from, to))
        };
        let pairs = |smiles: &[u32]| {
            let both = run.taken.iter().zip(smiles);
            let both = both.map(|(day, smile)| (went(lenders[0], *day), went(lenders[1], *smile)));
            together(&both.collect::<Vec<(f64, f64)>>())
        };
        assert!(pairs(&run.smiles) > 0.7, "{from}: {}", pairs(&run.smiles));
        assert!(pairs(&before.smiles).abs() < 0.3, "{from}");
    }
}

#[test]
fn a_minute_later_most_paths_keep_the_day_of_their_smile() {
    let world = a_market_that_wakes(FROM);
    for form in WITH_A_LIKE_SMILE {
        let ((_, before), (_, after)) = (at(&world, 100, form), at(&world, 101, form));
        for (one, other) in before.runs.iter().zip(&after.runs) {
            let same = one.smiles.iter().zip(&other.smiles);
            let same = same.filter(|(one, other)| one == other).count();
            assert!(same as f64 > 0.6 * DICE.paths as f64, "{form:?}: {same}");
        }
    }
}
