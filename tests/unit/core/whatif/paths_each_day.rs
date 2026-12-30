use super::*;
use crate::whatif::behind::tests::{MadeDay, RULE, World, left, made_day};
use crate::whatif::judging::{LIKE_AN_HOUR, WHOLE};
use crate::whatif::like::tests::a_market_that_wakes;
use crate::whatif::made::weekdays;
use crate::whatif::paths::paths;
use crate::whatif::paths::tests::DICE;
use crate::whatif::walk::tests::Bell;
use time::macros::date;

const FROM: usize = 60;
const A_GAP: usize = 200;
const WITHOUT: usize = 7;
const OF_ANOTHER_VIX: usize = 9;

fn market() -> (World, MadeDay) {
    let mut world = a_market_that_wakes(60);
    world.days[WITHOUT].untold = vec![A_GAP];
    world.days[OF_ANOTHER_VIX].vix *= 1.3;
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let day = left(dates[140], dates[141], 1);
    (world, made_day(day, &mut Bell::new(5), (1.0, 0.0, 0.0)))
}

#[test]
fn each_past_day_is_one_line_and_the_dice_only_choose_among_them() {
    let (world, today) = market();
    let known = world.known(&today, FROM);
    let behind = world.behind(today.day, WHOLE);
    let around: (_, _, &dyn Dialled) = (&known, &behind, &RULE);
    let drawn = paths(&known, &behind, &RULE, DICE).unwrap();
    let each = each_day(around, &drawn).unwrap();
    assert_eq!(each.lines.count, world.days.len());
    assert_eq!(each.weights.len(), world.days.len());
    let less = each.weights[OF_ANOTHER_VIX] / each.weights[OF_ANOTHER_VIX + 1];
    let by_hand = (-0.5 * (1.3_f64.ln() / 0.2).powi(2)).exp();
    assert!((less - by_hand).abs() < 1e-9, "{less} for {by_hand}");
    let last = drawn.minutes() - 1;
    let mut same = 0;
    for (path, day) in drawn.runs[0].taken.iter().enumerate() {
        let day = *day as usize;
        assert!(each.weights[day] > 0.0);
        if each.ends_early[day] {
            continue;
        }
        let to_bits = |of: &Paths, line: usize, at: usize| of.spot(at)[line].to_bits();
        assert!((0..=last).all(|at| to_bits(&drawn, path, at) == to_bits(&each.lines, day, at)));
        same += 1;
    }
    assert!(same > DICE.paths / 2, "{same}");
}

#[test]
fn a_day_that_cannot_lend_a_later_run_ends_there_and_is_named() {
    let (world, today) = market();
    let known = world.known(&today, FROM);
    let behind = world.behind(today.day, WHOLE);
    let drawn = paths(&known, &behind, &RULE, DICE).unwrap();
    let each = each_day((&known, &behind, &RULE), &drawn).unwrap();
    let early: Vec<usize> = (0..each.lines.count)
        .filter(|day| each.ends_early[*day])
        .collect();
    assert_eq!(early, [WITHOUT]);
    let at = |minute: usize| each.lines.spot(minute - FROM)[WITHOUT];
    let joins: Vec<usize> = each.lines.runs.iter().map(|run| run.run.from).collect();
    let ends = joins.iter().rfind(|join| **join < A_GAP).copied().unwrap();
    assert!(ends > FROM && at(ends).is_finite() && at(ends + 1).is_nan());
}

#[test]
fn where_a_line_joins_several_days_each_is_still_carried_on_by_itself() {
    let (world, today) = market();
    let known = world.known(&today, FROM);
    let behind = world.behind(today.day, LIKE_AN_HOUR);
    let drawn = paths(&known, &behind, &RULE, DICE).unwrap();
    let each = each_day((&known, &behind, &RULE), &drawn).unwrap();
    let first = &each.lines.runs[0];
    assert!(
        first
            .taken
            .iter()
            .enumerate()
            .all(|(line, day)| { line == *day as usize || each.weights[line] == 0.0 })
    );
}
