use super::tests::{M, RULE, failing, fast_error, mark, set};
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
fn settled_options_are_ties_that_keep_a4_from_passing_at_the_close() {
    let days = with_settled_closes();
    assert_eq!(failing(&days), ["A4", "A5", "A6"]);
    let fourth = mark(&days, Scope::FreeDays, "A4");
    for check in &fourth.checks {
        let of_half = check.after == After::Close;
        let share = if of_half { 0.5 } else { 1.0 };
        assert_eq!((check.found, check.days), (Some(share), 60), "{check:?}");
    }
}

#[test]
fn without_settled_options_only_living_ones_are_judged() {
    let days = with_settled_closes();
    let held = marks(
        &days,
        RULE,
        (Scope::FreeDays, &Limits::WITHOUT_SETTLED),
        400,
    );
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
    assert_ne!(Limits::WITHOUT_SETTLED.sha256(), Limits::PLAN.sha256());
}

#[test]
fn without_settled_options_a4_also_asks_that_luck_alone_would_hardly_win_as_many_days() {
    let days = with_settled_closes();
    let checks = |limits: &Limits, scope, name: &str| {
        let held = marks(&days, RULE, (scope, limits), 20);
        let mark = held.into_iter().find(|mark| mark.name == name).unwrap();
        let luck = mark.checks.into_iter();
        luck.filter(|check| check.what == "by_luck")
            .collect::<Vec<Check>>()
    };
    let found = checks(&Limits::WITHOUT_SETTLED, Scope::FreeDays, "A4");
    assert_eq!(found.len(), 2 * 2 * 2);
    for check in &found {
        let chance = 0.5_f64.powi(check.days as i32);
        assert!(check.passed && check.needed == 0.025, "{check:?}");
        let found = check.found.unwrap() / chance;
        assert!((found - 1.0).abs() < 1e-9, "{check:?}");
    }
    assert!(checks(&Limits::PLAN, Scope::FreeDays, "A4").is_empty());
    assert!(checks(&Limits::WITHOUT_SETTLED, Scope::Year2024, "A4").is_empty());
    for later in ["A5", "A6"] {
        assert!(checks(&Limits::WITHOUT_SETTLED, Scope::FreeDays, later).is_empty());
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
    let judged = |limits| {
        let held = marks(&days, RULE, (Scope::FreeDays, limits), 20);
        held.into_iter().find(|mark| mark.name == "A4").unwrap()
    };
    assert!(judged(&Limits::PLAN).passed);
    let failed: Vec<Check> = judged(&Limits::WITHOUT_SETTLED)
        .checks
        .into_iter()
        .filter(|check| !check.passed)
        .collect();
    assert!(!failed.is_empty() && failed.iter().all(|check| check.what == "by_luck"));
}
