use super::*;
use crate::whatif::form::Key;
use crate::whatif::judge::Missed;
use crate::whatif::made::weekdays;
use time::macros::date;

pub(crate) const RULE: usize = SIMPLE;
pub(crate) const M: f64 = 1.0;
const K: f64 = 1.1;

pub(crate) fn set() -> Vec<DayErrors> {
    let years = [
        date!(2020 - 03 - 02),
        date!(2021 - 03 - 01),
        date!(2022 - 03 - 01),
    ];
    years
        .into_iter()
        .flat_map(|from| weekdays(from, 20))
        .enumerate()
        .map(|(at, date)| day(date, at % 2))
        .collect()
}

fn day(date: time::Date, days_left: usize) -> DayErrors {
    let groups = match days_left {
        0 => vec![Group::LastHour, Group::ExpiryDay],
        _ => vec![Group::OneLeft],
    };
    let mut rows = Vec::new();
    for after in After::ALL {
        for group in &groups {
            for hour in Hour::ALL {
                for distance in Distance::JUDGED {
                    rows.push(Row {
                        key: Key {
                            after,
                            group: *group,
                            way: Way::Fall,
                        },
                        hour,
                        distance,
                        settled: false,
                        options: 2,
                        errors: vec![2.0 * M, 2.0 * K, 2.0 * 0.7],
                    });
                }
            }
        }
    }
    let far = Far {
        options: 3,
        real: 30.0,
        predicted: vec![20.0, 45.0, 30.0],
    };
    let fast = Way::ALL.into_iter().flat_map(|way| {
        let far = far.clone();
        After::MARKED.into_iter().map(move |after| Fast {
            way,
            after,
            start: 0,
            settled: false,
            options: 4,
            errors: vec![4.0 * M, 4.0 * K, 4.0 * 0.7],
            puts: far.clone(),
            calls: far.clone(),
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

pub(crate) fn failing(days: &[DayErrors]) -> Vec<&'static str> {
    marks(days, RULE, (Scope::FreeDays, &Limits::PLAN), 400)
        .into_iter()
        .filter(|mark| !mark.passed)
        .map(|mark| mark.name)
        .collect()
}

pub(crate) fn mark(days: &[DayErrors], scope: Scope, name: &str) -> Mark {
    let marks = marks(days, RULE, (scope, &Limits::PLAN), 400);
    let found = marks.into_iter().find(|mark| mark.name == name);
    found.unwrap_or_else(|| panic!("no mark {name}"))
}

pub(crate) fn fast_error(day: &mut DayErrors, way: Way, error: f64) {
    for fast in day.fast.iter_mut().filter(|fast| fast.way == way) {
        fast.errors[RULE] = 4.0 * error;
    }
}

#[test]
fn a_rule_a_third_better_everywhere_passes_every_mark_with_its_counts() {
    let days = set();
    let names: Vec<&str> = marks(&days, RULE, (Scope::FreeDays, &Limits::PLAN), 100)
        .iter()
        .map(|mark| mark.name)
        .collect();
    assert_eq!(names, ["A1", "A2", "A3", "A4", "A5", "A6", "A7", "A8"]);
    assert_eq!(failing(&days), Vec::<&str>::new());
    let first = mark(&days, Scope::FreeDays, "A1");
    assert_eq!(first.checks.len(), 4);
    let against_m = &first.checks[0];
    assert_eq!((against_m.against, against_m.days), (Some("m"), 60));
    assert!((against_m.found.unwrap() - 0.3).abs() < 1e-9);
    assert_eq!(against_m.needed, 0.05);
    let sixth = mark(&days, Scope::FreeDays, "A6");
    assert!(sixth.checks.iter().all(|check| check.days == 40));
    let fifth = mark(&days, Scope::FreeDays, "A5");
    assert!(fifth.checks.iter().all(|check| check.days == 58));
}

#[test]
fn a1_fails_alone_when_the_gain_over_all_days_is_three_in_a_hundred() {
    let mut days = set();
    for row in days.iter_mut().flat_map(|day| &mut day.rows) {
        row.errors[RULE] = 2.0 * 0.97;
    }
    assert_eq!(failing(&days), ["A1"]);
}

#[test]
fn a2_fails_with_a5_when_fast_rises_gain_ten_in_a_hundred() {
    let mut days = set();
    for (at, day) in days.iter_mut().enumerate() {
        let error = if at < 20 { 0.98 } else { 0.84 };
        fast_error(day, Way::Rise, error);
    }
    assert_eq!(failing(&days), ["A2", "A5"]);
    let checks = mark(&days, Scope::FreeDays, "A2").checks;
    let failed: Vec<&str> = checks
        .iter()
        .filter(|check| !check.passed)
        .map(|check| check.on)
        .collect();
    assert_eq!(failed, ["fast_rises", "fast_rises"]);
}

#[test]
fn a3_fails_alone_when_one_day_makes_the_whole_gain() {
    let mut days = set();
    for (at, day) in days.iter_mut().enumerate() {
        for row in &mut day.rows {
            row.errors = match at {
                7 => vec![100.0, 100.0, 10.0],
                _ => vec![2.0 * M, 2.0 * K, 2.0 * 1.02],
            };
        }
    }
    assert_eq!(failing(&days), ["A3"]);
    let checks = mark(&days, Scope::FreeDays, "A3").checks;
    let share = checks[0].found.unwrap();
    assert!((0.4..0.8).contains(&share), "{share}");
}

#[test]
fn a4_fails_with_a5_when_the_rule_wins_too_few_fast_days_and_a_tie_is_no_win() {
    let mut days = set();
    for (at, day) in days.iter_mut().enumerate() {
        let error = match (at < 20, at % 5) {
            (true, 0..=2) => M,
            (false, 0) => M,
            _ => 0.5,
        };
        fast_error(day, Way::Fall, error);
    }
    let fourth = mark(&days, Scope::FreeDays, "A4");
    assert!(fourth.passed);
    assert!((fourth.checks[0].found.unwrap() - 40.0 / 60.0).abs() < 1e-9);
    for day in &mut days[20..27] {
        fast_error(day, Way::Fall, M);
    }
    let fourth = mark(&days, Scope::FreeDays, "A4");
    assert!((fourth.checks[0].found.unwrap() - 35.0 / 60.0).abs() < 1e-9);
    assert_eq!(fourth.checks[0].days, 60);
    assert_eq!(failing(&days), ["A4", "A5"]);
}

#[test]
fn a5_fails_alone_when_the_two_days_of_the_largest_gain_carry_the_rest() {
    let mut days = set();
    for (at, day) in days.iter_mut().enumerate() {
        fast_error(day, Way::Fall, 0.95);
        if at == 25 || at == 50 {
            for fast in day.fast.iter_mut().filter(|fast| fast.way == Way::Fall) {
                fast.errors = vec![4.0 * 8.0, 4.0 * 8.0, 4.0 * 0.5];
            }
        }
    }
    assert_eq!(failing(&days), ["A5"]);
    let fifth = mark(&days, Scope::FreeDays, "A5");
    assert!((fifth.checks[0].found.unwrap() - 0.05).abs() < 1e-9);
}

#[test]
fn a6_fails_alone_when_2020_carries_the_rest() {
    let mut days = set();
    for (at, day) in days.iter_mut().enumerate() {
        fast_error(day, Way::Fall, if at < 20 { 0.3 } else { 0.95 });
    }
    assert_eq!(failing(&days), ["A6"]);
}

#[test]
fn a7_fails_alone_when_one_group_pays_for_the_others() {
    let mut days = set();
    for row in days.iter_mut().flat_map(|day| &mut day.rows) {
        if row.hour == Hour::Afternoon {
            row.errors[RULE] = 2.0 * 1.06;
        }
    }
    assert_eq!(failing(&days), ["A7"]);
    let seventh = mark(&days, Scope::FreeDays, "A7");
    let failed: Vec<&str> = seventh
        .checks
        .iter()
        .filter(|check| !check.passed)
        .map(|check| check.on)
        .collect();
    assert_eq!(failed, ["after_13_30", "after_13_30"]);
    assert_eq!(seventh.checks.len(), 18);
    for row in days.iter_mut().flat_map(|day| &mut day.rows) {
        if row.hour == Hour::Afternoon {
            row.errors[RULE] = 2.0 * 1.04;
        }
    }
    assert_eq!(failing(&days), Vec::<&str>::new());
}

#[test]
fn a8_fails_alone_when_far_puts_on_fast_falls_are_priced_too_low() {
    let mut days = set();
    for fast in days.iter_mut().flat_map(|day| &mut day.fast) {
        if fast.way == Way::Fall {
            fast.puts.predicted[RULE] = 30.0 * 0.88;
        }
    }
    assert_eq!(failing(&days), ["A8"]);
    let eighth = mark(&days, Scope::FreeDays, "A8");
    assert_eq!(eighth.checks.len(), 8);
    let low = eighth.checks.iter().find(|check| !check.passed).unwrap();
    assert_eq!(low.on, "puts_on_fast_falls");
    assert!((low.found.unwrap() - -0.12).abs() < 1e-9);
}

#[test]
fn days_with_two_or_more_left_and_the_options_beyond_3_percent_carry_no_mark() {
    let mut days = set();
    let clean = marks(&days, RULE, (Scope::FreeDays, &Limits::PLAN), 100);
    let mut far = day(date!(2022 - 06 - 01), 1);
    far.days_left = 3;
    for row in &mut far.rows {
        row.key.group = Group::More;
        row.errors[RULE] = 500.0;
    }
    fast_error(&mut far, Way::Fall, 500.0);
    days.push(far);
    for day in &mut days {
        let mut beyond = day.rows[0].clone();
        beyond.distance = Distance::Beyond;
        beyond.errors[RULE] = 500.0;
        day.rows.push(beyond);
    }
    assert_eq!(
        marks(&days, RULE, (Scope::FreeDays, &Limits::PLAN), 100),
        clean
    );
}

#[test]
fn in_2024_fast_falls_and_rises_are_judged_together_and_37_days_need_23_wins() {
    let mut days: Vec<DayErrors> = set().into_iter().take(24).collect();
    for (at, day) in days.iter_mut().enumerate() {
        day.fast.retain(|fast| fast.way == Way::Fall || at < 13);
    }
    let names: Vec<&str> = marks(&days, RULE, (Scope::Year2024, &Limits::PLAN), 100)
        .iter()
        .map(|mark| mark.name)
        .collect();
    assert_eq!(names, ["A1", "A2", "A3", "A4", "A5", "A7", "A8"]);
    let lose = |days: &mut [DayErrors], count: usize| {
        for (at, day) in days.iter_mut().enumerate() {
            fast_error(day, Way::Fall, if at < count { M } else { 0.5 });
        }
    };
    lose(&mut days, 14);
    let fourth = mark(&days, Scope::Year2024, "A4");
    assert_eq!(fourth.checks[0].on, "fast_days");
    assert_eq!(fourth.checks[0].days, 37);
    assert!(fourth.passed, "{:?}", fourth.checks[0]);
    let lucky = fourth.checks[0].by_luck.unwrap();
    assert!((lucky - 0.0939).abs() < 1e-3, "23 of 37: {lucky}");
    lose(&mut days, 15);
    assert!(!mark(&days, Scope::Year2024, "A4").passed);
}

#[test]
fn a_day_that_falls_and_rises_fast_is_drawn_again_as_one() {
    let mut days = set();
    let gains = |days: &mut [DayErrors]| {
        for (at, day) in days.iter_mut().enumerate() {
            let error = if at % 3 == 0 { 1.75 } else { 0.5 };
            fast_error(day, Way::Fall, error);
            fast_error(day, Way::Rise, error);
        }
    };
    gains(&mut days);
    let drawn = |days: &[DayErrors]| {
        let third = mark(days, Scope::Year2024, "A3");
        let fast = third
            .checks
            .into_iter()
            .find(|check| check.on == "fast_days");
        fast.unwrap()
    };
    let both = drawn(&days);
    assert_eq!(both.days, 60, "each day once");
    let mut one_way = days.clone();
    for day in &mut one_way {
        day.fast.retain(|fast| fast.way == Way::Fall);
    }
    assert_eq!(drawn(&one_way).found, both.found);
}

#[test]
fn sensex_is_asked_for_a1_and_for_a2_on_its_fast_days_together() {
    let days = set();
    let held = marks(&days, RULE, (Scope::Sensex, &Limits::PLAN), 100);
    let names: Vec<&str> = held.iter().map(|mark| mark.name).collect();
    assert_eq!(names, ["A1", "A2"]);
    assert!(held[1].checks.iter().all(|check| check.on == "fast_days"));
    assert_eq!(held[1].checks[0].days, 120);
}

#[test]
fn a_mark_without_a_day_is_not_passed() {
    let held = marks(&[], RULE, (Scope::FreeDays, &Limits::PLAN), 100);
    assert_eq!(held.len(), 8);
    assert!(held.iter().all(|mark| !mark.passed));
    let none = &held[0].checks[0];
    assert_eq!((none.found, none.days), (None, 0));
}
