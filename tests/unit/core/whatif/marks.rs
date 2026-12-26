use super::*;
use crate::whatif::form::Key;
use crate::whatif::judge::Missed;
use crate::whatif::made::weekdays;
use time::macros::date;

pub(crate) const RULE: usize = 2;
const M: f64 = 1.0;
const K: f64 = 1.1;

fn set() -> Vec<DayErrors> {
    let years = [
        date!(2020 - 03 - 02),
        date!(2021 - 03 - 01),
        date!(2022 - 03 - 01),
    ];
    let dates = years.into_iter().flat_map(|from| weekdays(from, 20));
    dates
        .enumerate()
        .map(|(at, date)| day(date, at % 2))
        .collect()
}

fn day(date: Date, days_left: usize) -> DayErrors {
    let groups = match days_left {
        0 => vec![Group::LastHour, Group::ExpiryDay],
        _ => vec![Group::OneLeft],
    };
    let mut rows = Vec::new();
    for key in Key::all().filter(|key| groups.contains(&key.group)) {
        for hour in Hour::ALL {
            for distance in Distance::JUDGED {
                rows.push(Row {
                    key,
                    hour,
                    distance,
                    settled: false,
                    options: 2,
                    errors: vec![2.0 * M, 2.0 * K, 2.0 * 0.7],
                });
            }
        }
    }
    let priced = Priced {
        options: 3,
        real: 30.0,
        time_value: 20.0,
        predicted: vec![20.0, 45.0, 30.0],
    };
    let fast = Way::ALL.into_iter().flat_map(|way| {
        let priced = priced.clone();
        After::MARKED.into_iter().map(move |after| Fast {
            way,
            after,
            start: 0,
            settled: false,
            options: 4,
            errors: vec![4.0 * M, 4.0 * K, 4.0 * 0.7],
            settles_at: 25_000.0,
            near: priced.clone(),
            far_puts: priced.clone(),
            far_calls: priced.clone(),
        })
    });
    DayErrors {
        gaps: [None; 2],
        date,
        days_left,
        vix: 12.0,
        largest: [0.01; 2],
        rows,
        fast: fast.collect(),
        missed: Missed::new(),
    }
}

fn held(days: &[DayErrors], scope: Scope) -> Vec<Mark> {
    marks(days, RULE, (scope, &Limits::PLAN), 200)
}

fn failed(days: &[DayErrors], scope: Scope) -> Vec<(&'static str, &'static str, &'static str)> {
    let mut failed = Vec::new();
    for mark in held(days, scope) {
        let judging = mark.checks.iter().filter(|check| check.judges);
        let wrong = judging.filter(|check| !check.passed);
        let wrong: Vec<_> = wrong
            .map(|check| (mark.name, check.on, check.way))
            .collect();
        assert_eq!(mark.passed, wrong.is_empty(), "{mark:?}");
        failed.extend(wrong);
    }
    failed.dedup();
    failed
}

fn fast_on(days: &mut [DayErrors], way: Way, change: impl Fn(usize, &mut Fast)) {
    for (at, day) in days.iter_mut().enumerate() {
        for fast in day.fast.iter_mut().filter(|fast| fast.way == way) {
            change(at, fast);
        }
    }
}

fn near(found: Option<f64>, expected: f64) {
    let found = found.unwrap();
    assert!((found - expected).abs() < 1e-9, "{found} for {expected}");
}

#[test]
fn a_rule_a_third_better_everywhere_passes_the_three_marks_with_their_counts() {
    let days = set();
    let held = held(&days, Scope::FreeDays);
    let names: Vec<_> = held.iter().map(|mark| (mark.name, mark.asks)).collect();
    let expected = [
        ("A1", "never_clearly_worse"),
        ("A2", "near_options_priced_fairly"),
        ("A3", "far_options_priced_fairly"),
    ];
    assert_eq!(names, expected);
    assert_eq!(failed(&days, Scope::FreeDays), []);
    let first = &held[0].checks;
    assert_eq!(first.len(), 2 * 3 * (2 + 3 + 3 + 3));
    near(first[0].found, 0.7 / M - 1.0);
    assert_eq!((first[0].needed, first[0].days), (0.05, 60));
    let judging = |checks: &[Check]| checks.iter().filter(|check| check.judges).count();
    assert_eq!(judging(first), 2 * 2 * (2 + 3 + 3 + 3));
    assert_eq!((held[1].checks.len(), judging(&held[1].checks)), (4, 4));
    assert_eq!((held[2].checks.len(), judging(&held[2].checks)), (24, 12));
    let days: Vec<usize> = held[2].checks[..3].iter().map(|check| check.days).collect();
    assert_eq!(days, [60, 40, 58]);
}

#[test]
fn a_loss_on_rises_is_not_paid_for_by_falls_in_any_set() {
    let mut days = set();
    for row in days.iter_mut().flat_map(|day| &mut day.rows) {
        let lost = row.key.way == Way::Rise && row.hour == Hour::Noon;
        row.errors[RULE] = if lost { 2.0 * 1.06 } else { 2.0 * 0.5 };
    }
    let noon = Hour::Noon.name();
    assert_eq!(failed(&days, Scope::FreeDays), [("A1", noon, "rise")]);
    let first = &held(&days, Scope::FreeDays)[0];
    let both = first
        .checks
        .iter()
        .find(|check| (check.on, check.way) == (noon, "both"));
    let both = both.unwrap();
    assert!(both.passed && !both.judges, "shown beside: {both:?}");
    for row in days.iter_mut().flat_map(|day| &mut day.rows) {
        row.errors[RULE] = 2.0 * 1.04;
    }
    assert_eq!(failed(&days, Scope::FreeDays), []);
    for row in days.iter_mut().flat_map(|day| &mut day.rows) {
        row.errors = vec![2.0 * 1.1, 2.0 * 1.0, 2.0 * 1.04];
    }
    assert_eq!(
        failed(&days, Scope::FreeDays),
        [],
        "the better one may be k"
    );
    let mut days = set();
    fast_on(&mut days, Way::Fall, |_, fast| {
        fast.errors[RULE] = 4.0 * 1.06
    });
    assert_eq!(
        failed(&days, Scope::FreeDays),
        [("A1", "fast_days", "fall")]
    );
}

#[test]
fn a_group_judges_with_twenty_days_and_is_shown_with_fewer() {
    let group = |days: &[DayErrors]| {
        let first = held(days, Scope::FreeDays).swap_remove(0);
        let mut checks = first.checks.into_iter();
        let last = |check: &Check| (check.on, check.way) == ("last_hour", "fall");
        let check = checks.find(last).unwrap();
        (check.days, check.judges, check.passed)
    };
    let mut days = set();
    for row in days.iter_mut().flat_map(|day| &mut day.rows) {
        if row.key.group == Group::LastHour {
            row.errors[RULE] = 20.0;
        }
    }
    let held_by = |days: &mut Vec<DayErrors>, count: usize| {
        let mut kept = 0;
        days.retain(|day| {
            kept += usize::from(day.days_left == 0);
            day.days_left == 1 || kept <= count
        });
    };
    held_by(&mut days, 20);
    assert_eq!(group(&days), (20, true, false));
    held_by(&mut days, 19);
    assert_eq!(group(&days), (19, false, false));
    held_by(&mut days, 0);
    assert_eq!(group(&days), (0, false, false));
}

#[test]
fn near_options_are_held_against_their_time_value_and_each_side_by_itself() {
    let mut days = set();
    let off_by = |days: &mut [DayErrors], way, off: f64| {
        fast_on(days, way, |_, fast| {
            fast.near.predicted[RULE] = 30.0 + 20.0 * off
        });
    };
    off_by(&mut days, Way::Fall, 0.07);
    off_by(&mut days, Way::Rise, -0.07);
    assert_eq!(failed(&days, Scope::FreeDays), []);
    near(held(&days, Scope::FreeDays)[1].checks[0].found, 0.07);
    off_by(&mut days, Way::Rise, -0.08);
    let rises = [("A2", "near_options", "rise")];
    assert_eq!(failed(&days, Scope::FreeDays), rises);
}

#[test]
fn far_puts_judge_on_falls_and_far_calls_on_rises_and_the_other_two_are_shown() {
    let mut days = set();
    fast_on(&mut days, Way::Fall, |_, fast| {
        fast.far_calls.predicted[RULE] = 60.0;
        fast.far_puts.predicted[RULE] = 30.0 * 0.91;
    });
    assert_eq!(failed(&days, Scope::FreeDays), []);
    let checks = &held(&days, Scope::FreeDays)[2].checks;
    let calls = checks
        .iter()
        .filter(|check| (check.on, check.way) == ("far_calls", "fall"));
    assert!(calls.clone().count() == 6 && calls.clone().all(|check| !check.judges));
    near(calls.clone().next().unwrap().found, 1.0);
    fast_on(&mut days, Way::Fall, |_, fast| {
        fast.far_puts.predicted[RULE] = 30.0 * 0.89
    });
    assert_eq!(failed(&days, Scope::FreeDays), [("A3", "far_puts", "fall")]);
}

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
            25 | 50 => 30.0 - 90.0,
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
fn an_exam_judges_both_sides_together_and_a_price_only_by_its_whole_range() {
    let mut days = set();
    fast_on(&mut days, Way::Rise, |_, fast| {
        fast.errors[RULE] = 4.0 * 1.2
    });
    for scope in [Scope::Year2024, Scope::Sensex] {
        assert_eq!(failed(&days, scope), []);
        let first = held(&days, scope).swap_remove(0);
        let judging = first.checks.iter().filter(|check| check.judges);
        let judging: Vec<_> = judging.map(|check| (check.on, check.way)).collect();
        let both = [("all_days", "both"), ("fast_days", "both")];
        assert_eq!(judging, both.repeat(2), "a year's groups are shown");
        assert_eq!(first.checks.len(), 2 * 3 * 11);
        let fast = &first.checks[2 * 11 + 1];
        assert_eq!((fast.on, fast.way, fast.days), ("fast_days", "both", 60));
        let rises = first
            .checks
            .iter()
            .find(|check| (check.on, check.way) == ("fast_days", "rise"));
        assert!(!rises.unwrap().passed, "shown");
    }
    fast_on(&mut days, Way::Fall, |at, fast| {
        fast.near.predicted[RULE] = if at % 2 == 0 { 10.0 } else { 58.0 };
        fast.far_puts.predicted[RULE] = 30.0 * 1.2;
    });
    let exam = held(&days, Scope::Year2024);
    let near = &exam[1].checks[0];
    let [low, high] = near.range.unwrap();
    assert!(
        near.found.unwrap() > 0.075 && low < 0.075 && high > 0.2,
        "{near:?}"
    );
    assert!(exam[1].passed && !exam[2].passed);
    assert_eq!(
        exam[2].checks.len(),
        8,
        "nothing is asked without a year or a day"
    );
    assert_eq!(failed(&days, Scope::Year2024), [("A3", "far_puts", "fall")]);
    let free = failed(&days, Scope::FreeDays);
    assert!(free.contains(&("A2", "near_options", "fall")), "{free:?}");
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
fn a_mark_without_a_day_is_not_passed() {
    let held = held(&[], Scope::FreeDays);
    assert_eq!(held.len(), 3);
    assert!(held.iter().all(|mark| !mark.passed));
    let none = &held[0].checks[0];
    assert_eq!((none.found, none.days), (None, 0));
}

#[test]
fn a_mark_in_which_nothing_judges_is_not_passed() {
    let checks = held(&set(), Scope::FreeDays).swap_remove(0).checks;
    assert!(all_that_judge(&checks));
    let shown = checks.iter().filter(|check| !check.judges).cloned();
    let shown: Vec<Check> = shown.collect();
    assert!(!shown.is_empty() && shown.iter().all(|check| check.passed));
    assert!(!all_that_judge(&shown));
    let mut one = shown.clone();
    one.extend(checks.into_iter().find(|check| check.judges));
    assert!(all_that_judge(&one));
    one.last_mut().unwrap().passed = false;
    assert!(!all_that_judge(&one));
}
