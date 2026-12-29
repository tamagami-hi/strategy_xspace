use super::*;
use crate::whatif::marks::marks;
use crate::whatif::marks::tests::{RULE, day, set};

fn further() -> Vec<DayErrors> {
    let days = set().into_iter().enumerate();
    days.map(|(at, held)| day(held.date, 2 + at % 2)).collect()
}

fn told(days: &[DayErrors]) -> Told {
    marks_told(days, RULE, &Limits::PLAN, (200, 1))
}

fn passed(marks: &[Mark]) -> Vec<bool> {
    marks.iter().map(|mark| mark.passed).collect()
}

#[test]
fn the_marks_are_read_on_days_with_2_or_more_left_and_on_those_alone() {
    let further = further();
    let held = told(&further);
    assert_eq!(passed(&held.marks), [true, true, true]);
    let names = held.marks[0].checks.iter().map(|check| check.on);
    let names: Vec<&str> = names.collect();
    assert!(!names.contains(&"0") && !names.contains(&"1") && names.contains(&"to_1_percent"));
    let at_the_close = held.marks[1].checks.last().unwrap();
    assert_eq!((at_the_close.days, at_the_close.passed), (60, true));

    let mut every = set();
    let near = marks(&every, RULE, (Scope::FreeDays, &Limits::PLAN), 200);
    every.extend(further.iter().map(|held| DayErrors {
        date: held.date.saturating_add(time::Duration::days(3_000)),
        ..held.clone()
    }));
    let both = marks(&every, RULE, (Scope::FreeDays, &Limits::PLAN), 200);
    assert_eq!(both, near);
    every.retain(|day| day.days_left > 1);
    let alone = told(&every);
    assert_eq!(alone.marks[1], held.marks[1]);
}

#[test]
fn a_right_rule_is_the_one_told_with_its_misses_set_on_nothing_and_its_scatter_kept() {
    let mut days = further();
    for (at, fast) in days.iter_mut().flat_map(|day| &mut day.fast).enumerate() {
        let part = &mut fast.near;
        part.predicted[RULE] = part.real + part.time_value * (0.3 + 0.01 * (at % 3) as f64);
    }
    let row = |days: &mut Vec<DayErrors>, by: f64| {
        for row in days.iter_mut().flat_map(|day| &mut day.rows) {
            row.errors[RULE] = by * row.errors[0];
        }
    };
    row(&mut days, 1.4);
    let held = told(&days);
    assert_eq!(passed(&held.marks), [false, false, true]);
    assert_eq!(held.a_right_rule_holds_them, Some(1.0));

    for (at, fast) in days.iter_mut().flat_map(|day| &mut day.fast).enumerate() {
        let part = &mut fast.near;
        let off = if at % 7 < 3 { 0.9 } else { -0.3 };
        part.predicted[RULE] = part.real + part.time_value * off;
    }
    let scattered = told(&days).a_right_rule_holds_them.unwrap();
    assert!((0.0..0.7).contains(&scattered), "{scattered}");
}

#[test]
fn where_no_fast_day_is_held_nothing_can_be_said_of_a_right_rule() {
    let mut days = further();
    days.iter_mut().for_each(|day| day.fast.clear());
    assert_eq!(told(&days).a_right_rule_holds_them, None);
    assert_eq!(told(&[]).a_right_rule_holds_them, None);
}
