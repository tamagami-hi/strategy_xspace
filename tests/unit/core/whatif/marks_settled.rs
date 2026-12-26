use super::tests::{M, RULE, fast_error, mark, set};
use super::*;

fn with_settled_closes() -> Vec<DayErrors> {
    let mut days = set();
    for way in Way::ALL {
        days.iter_mut().for_each(|day| fast_error(day, way, 0.5));
    }
    for day in days.iter_mut().filter(|day| day.days_left == 0) {
        let last = |after, group| after == After::Sixty && group == Group::LastHour;
        for row in &mut day.rows {
            if row.key.after == After::Close || last(row.key.after, row.key.group) {
                row.settled = true;
                row.errors.fill(2.0);
            }
        }
        for fast in &mut day.fast {
            if fast.after == After::Close {
                fast.settled = true;
                fast.errors.fill(4.0);
            }
        }
    }
    days
}

#[test]
fn an_option_that_has_settled_leaves_the_marks_and_the_last_hour_has_none_at_the_close() {
    let days = with_settled_closes();
    let held = marks(&days, RULE, (Scope::FreeDays, &Limits::PLAN), 400);
    let failed: Vec<&Mark> = held.iter().filter(|mark| !mark.passed).collect();
    assert!(failed.is_empty(), "{failed:?}");
    let days_of = |name: &str, on: &str, after| {
        let mark = held.iter().find(|mark| mark.name == name).unwrap();
        let found = mark
            .checks
            .iter()
            .find(|check| check.on == on && check.after == after);
        found.map(|check| check.days)
    };
    assert_eq!(days_of("A1", "all_days", After::Sixty), Some(60));
    assert_eq!(days_of("A1", "all_days", After::Close), Some(30));
    assert_eq!(days_of("A4", "fast_falls", After::Close), Some(30));
    assert_eq!(days_of("A7", "0", After::Sixty), Some(30));
    assert_eq!(days_of("A7", "0", After::Close), None);
    assert_eq!(days_of("A7", "last_hour", After::Sixty), None);
}

#[test]
fn a4_also_asks_that_luck_alone_would_hardly_win_as_many_days() {
    let days = with_settled_closes();
    let checks = |scope, name: &str| {
        let held = marks(&days, RULE, (scope, &Limits::PLAN), 20);
        let mark = held.into_iter().find(|mark| mark.name == name).unwrap();
        let luck = mark.checks.into_iter();
        luck.filter(|check| check.what == "by_luck")
            .collect::<Vec<Check>>()
    };
    let found = checks(Scope::FreeDays, "A4");
    assert_eq!(found.len(), 2 * 2 * 2);
    for check in &found {
        let chance = 0.5_f64.powi(check.days as i32);
        assert!(check.passed && check.needed == 0.025, "{check:?}");
        let found = check.found.unwrap() / chance;
        assert!((found - 1.0).abs() < 1e-9, "{check:?}");
    }
    assert!(checks(Scope::Year2024, "A4").is_empty());
    let shown = mark(&days, Scope::Year2024, "A4").checks;
    let shown: Vec<f64> = shown.iter().filter_map(|check| check.by_luck).collect();
    assert_eq!(shown.len(), 2 * 2, "beside each count, and no limit");
    for later in ["A5", "A6"] {
        assert!(checks(Scope::FreeDays, later).is_empty());
    }
}

#[test]
fn a4_fails_on_luck_alone_with_37_of_60_days_won() {
    let mut days = set();
    for (at, day) in days.iter_mut().enumerate() {
        let error = if at < 23 { M } else { 0.5 };
        Way::ALL
            .into_iter()
            .for_each(|way| fast_error(day, way, error));
    }
    let fourth = mark(&days, Scope::FreeDays, "A4");
    let failed: Vec<Check> = fourth
        .checks
        .into_iter()
        .filter(|check| !check.passed)
        .collect();
    assert!(!failed.is_empty() && failed.iter().all(|check| check.what == "by_luck"));
}
