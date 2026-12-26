use super::tests::{RULE, day, fast_on, held, near, set};
use super::*;
use time::macros::date;

#[test]
fn neither_2020_nor_the_two_days_that_help_most_may_carry_the_far_options() {
    let what = |days: &[DayErrors]| -> Vec<&'static str> {
        let third = held(days, Scope::FreeDays).swap_remove(2);
        let wrong = third.checks.into_iter();
        let wrong = wrong.filter(|check| check.judges && !check.passed);
        let mut wrong: Vec<_> = wrong.map(|check| check.what).collect();
        wrong.dedup();
        wrong
    };
    let mut days = set();
    fast_on(&mut days, Way::Rise, |at, fast| {
        fast.far_calls.predicted[RULE] = if at < 20 { 30.0 * 0.72 } else { 30.0 * 1.16 };
    });
    assert_eq!(what(&days), ["off_by_without_the_year"]);
    let mut days = set();
    fast_on(&mut days, Way::Rise, |at, fast| {
        fast.far_calls.predicted[RULE] = match at {
            25 | 51 => 30.0 - 80.0,
            _ => 30.0 * 1.16,
        };
    });
    assert_eq!(what(&days), ["off_by_without_the_best_days"]);
    fast_on(&mut days, Way::Rise, |_, fast| {
        let predicted = &mut fast.far_calls.predicted[RULE];
        *predicted = 60.0 - *predicted;
    });
    let below = "days that help lie on the other side of a sum below as well";
    assert_eq!(what(&days), ["off_by_without_the_best_days"], "{below}");
}

#[test]
fn the_two_days_are_taken_out_on_either_side_and_the_worse_result_counts() {
    let mut days = set();
    days.retain(|day| day.days_left == 1 && day.date.year() == 2021);
    days.truncate(5);
    let off = [0.30, 0.30, -0.20, -0.20, -0.19];
    fast_on(&mut days, Way::Rise, |at, fast| {
        fast.far_calls.predicted[RULE] = 30.0 * (1.0 + off[at])
    });
    let without = |days: &[DayErrors]| {
        let checks = held(days, Scope::FreeDays).swap_remove(2).checks;
        let mut checks = checks.into_iter().filter(|check| check.judges);
        let best = "off_by_without_the_best_days";
        let check = checks.find(|check| (check.what, check.way) == (best, "rise"));
        check.unwrap()
    };
    let below = without(&days);
    near(below.found, -0.59 / 3.0);
    assert_eq!((below.days, below.passed), (3, false));
    fast_on(&mut days, Way::Rise, |_, fast| {
        let predicted = &mut fast.far_calls.predicted[RULE];
        *predicted = 60.0 - *predicted;
    });
    let above = without(&days);
    near(above.found, 0.59 / 3.0);
    assert!(!above.passed);
}

#[test]
fn days_with_two_or_more_left_settled_options_and_those_beyond_3_percent_carry_no_mark() {
    let mut days = set();
    let clean = held(&days, Scope::FreeDays);
    let mut far = day(date!(2022 - 06 - 01), 1);
    far.days_left = 3;
    for row in &mut far.rows {
        row.key.group = Group::More;
        row.errors[RULE] = 500.0;
    }
    far.fast
        .iter_mut()
        .for_each(|fast| fast.errors[RULE] = 500.0);
    days.push(far);
    for day in &mut days {
        let beyond = day.rows.iter().map(|row| Row {
            distance: Distance::Beyond,
            errors: vec![0.0, 0.0, 500.0],
            ..row.clone()
        });
        let beyond: Vec<Row> = beyond.collect();
        let settled = day.rows.iter().map(|row| Row {
            settled: true,
            errors: vec![0.0, 0.0, 500.0],
            ..row.clone()
        });
        let settled: Vec<Row> = settled.collect();
        let mut fast = day.fast.clone();
        for fast in &mut fast {
            (fast.settled, fast.errors) = (true, vec![0.0, 0.0, 500.0]);
            fast.near.predicted[RULE] = 500.0;
        }
        day.rows.extend(beyond);
        day.rows.extend(settled);
        day.fast.extend(fast);
    }
    assert_eq!(held(&days, Scope::FreeDays), clean);
}

#[test]
fn the_close_of_an_expiry_day_carries_no_mark_though_its_options_have_not_settled() {
    let clean = held(&set(), Scope::FreeDays);
    let of = |days_left: usize| {
        let mut days = set();
        for day in days.iter_mut().filter(|day| day.days_left == days_left) {
            let at_the_close = |row: &&mut Row| row.key.after == After::Close;
            for row in day.rows.iter_mut().filter(at_the_close) {
                row.errors[RULE] = 500.0;
            }
            for fast in day
                .fast
                .iter_mut()
                .filter(|fast| fast.after == After::Close)
            {
                fast.errors[RULE] = 500.0;
                fast.near.predicted[RULE] = 500.0;
            }
        }
        held(&days, Scope::FreeDays)
    };
    assert_eq!(of(0), clean);
    assert_ne!(of(1), clean);
}
