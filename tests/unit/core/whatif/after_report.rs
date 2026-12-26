use super::*;
use crate::whatif::after::tests::{after_days, market};
use std::sync::OnceLock;

const LIMITS: Limits = Limits {
    least_days: 5,
    ..Limits::PLAN
};

fn right() -> &'static [AfterDay] {
    static DAYS: OnceLock<Vec<AfterDay>> = OnceLock::new();
    DAYS.get_or_init(|| after_days(&market(1.0, 0.0, 12)))
}

fn cooling() -> &'static [AfterDay] {
    static DAYS: OnceLock<Vec<AfterDay>> = OnceLock::new();
    DAYS.get_or_init(|| after_days(&market(1.0, 0.10, 12)))
}

fn judging(found: &[Check], way: Way) -> Vec<&Check> {
    let held = found.iter().filter(|check| check.judges);
    held.filter(|check| check.way == way).collect()
}

#[test]
fn a_market_that_follows_the_rule_passes_and_one_that_cools_fails_on_both_sides() {
    let (right, cooling) = (checks(right(), &LIMITS, 50), checks(cooling(), &LIMITS, 50));
    assert_eq!(right.len(), 2 * 2 * 3 * 4);
    for way in Way::ALL {
        let judged = judging(&right, way);
        let of: Vec<(Options, u64)> = judged.iter().map(|c| (c.options, c.minutes)).collect();
        let [near, far] = match way {
            Way::Fall => [Options::NearPuts, Options::FarPuts],
            Way::Rise => [Options::NearCalls, Options::FarCalls],
        };
        assert_eq!(of, [(near, 30), (far, 30), (near, 60), (far, 60)]);
        assert!(judged.iter().all(|check| check.since == Since::Furthest));
        for check in &judged {
            let needed = if check.options.are_near() {
                0.075
            } else {
                0.10
            };
            assert_eq!(
                (check.needed, check.outcome),
                (needed, Outcome::Passed),
                "{check:?}"
            );
            let ([low, high], off_by) = (check.range.unwrap(), check.off_by.unwrap());
            assert!(
                low <= off_by && off_by <= high && off_by.abs() < 0.03,
                "{check:?}"
            );
        }
        assert_eq!(side_s(&right, way), Outcome::Passed);
        assert_eq!(side_s(&cooling, way), Outcome::Failed);
        for check in judging(&cooling, way) {
            assert!(check.off_by.unwrap() > 0.03, "too dear: {check:?}");
        }
    }
}

#[test]
fn a_side_with_too_few_days_neither_passes_nor_fails() {
    let few = checks(right(), &Limits::PLAN, 20);
    for way in Way::ALL {
        assert_eq!(side_s(&few, way), Outcome::TooFewDays);
    }
    let one_failed = |outcome| {
        let mut found = checks(right(), &LIMITS, 20);
        let at = found.iter().position(|check| check.judges).unwrap();
        found[at].outcome = outcome;
        [Way::Fall, Way::Rise].map(|way| side_s(&found, way))
    };
    let [few, failed, passed] = [Outcome::TooFewDays, Outcome::Failed, Outcome::Passed];
    assert_eq!(one_failed(failed), [failed, passed]);
    assert_eq!(one_failed(few), [few, passed]);
}

#[test]
fn a_sum_is_measured_by_time_value_near_and_by_the_real_price_far_and_by_hand() {
    let mut days = right()[..2].to_vec();
    let mut moved = days.iter_mut().map(|day| &mut day.moves[0]);
    let (first, second) = (moved.next().unwrap(), moved.next().unwrap());
    assert_eq!(first.way, second.way);
    for (held, [real, predicted, time_value]) in
        [(first, [100.0, 103.0, 40.0]), (second, [60.0, 58.0, 10.0])]
    {
        for options in held.later[0].options.values_mut() {
            options.real = real;
            options.predicted = vec![predicted];
            options.time_value = time_value;
        }
    }
    let way = days[0].moves[0].way;
    days.iter_mut().for_each(|day| day.moves.truncate(1));
    let found = checks(&days, &LIMITS, 100);
    let of = |options: Options| {
        let of = |check: &&Check| (check.way, check.options) == (way, options);
        found.iter().find(of).unwrap()
    };
    for (options, by) in [(Options::NearPuts, 50.0), (Options::FarPuts, 160.0)] {
        let check = of(options);
        assert_eq!(
            (check.minutes, check.since, check.days),
            (30, Since::Furthest, 2)
        );
        assert!(
            (check.off_by.unwrap() - 1.0 / by).abs() < 1e-12,
            "{check:?}"
        );
    }
    assert_eq!(of(Options::FarPuts).range, Some([-2.0 / 60.0, 0.03]));
}

#[test]
fn the_report_puts_what_was_known_at_the_time_beside_what_was_not() {
    let report = after_json(cooling(), &LIMITS, 50);
    assert_eq!(report["sides"], json!({"fall": "failed", "rise": "failed"}));
    let days = cooling().len();
    assert_eq!(report["days"], json!(days));
    assert_eq!(
        report["fast_days"]["fall"],
        json!({"read": days, "too_late": 0})
    );
    let rows = report["side_by_side"].as_array().unwrap();
    assert_eq!(rows.len(), 2 * 2 * 3);
    let found = checks(cooling(), &LIMITS, 50);
    for row in rows {
        for (name, since) in [
            ("known_only_afterwards", Since::Furthest),
            ("known_at_the_time", Since::FirstFast),
        ] {
            let same = found.iter().find(|check| {
                (
                    json!(check.way.name()),
                    json!(check.options.name()),
                    json!(check.minutes),
                ) == (
                    row["after_a"].clone(),
                    row["options"].clone(),
                    row["minutes"].clone(),
                ) && check.since == since
            });
            assert_eq!(row[name]["off_by"], json!(same.unwrap().off_by));
            assert_eq!(row[name]["since"], since.name());
        }
    }
    let known = report["checks"].as_array().unwrap().iter();
    let known = known.filter(|row| row["known_at_the_time"] == true);
    assert!(
        known
            .clone()
            .all(|row| row["judges"] == false && row["since"] == "first_fast_minute")
    );
    assert_eq!(known.count(), 24);
    let left = report["left_over"].as_array().unwrap();
    let hour = left.iter().find(|row| row["minutes"] == 60).unwrap();
    assert_eq!(
        (&hour["after_a"], &hour["since"]),
        (&json!("fall"), &json!("furthest_point"))
    );
    assert!(
        (hour["mean"].as_f64().unwrap() + 0.10).abs() < 0.02,
        "{hour}"
    );
    let back = report["came_back"].as_array().unwrap();
    let expected: usize = cooling()
        .iter()
        .flat_map(|day| &day.moves)
        .filter(|m| m.back.is_some())
        .count();
    assert!(expected > 0 && back.len() == expected);
}

#[test]
fn every_move_has_a_line_for_each_time_after_it() {
    let text = after_csv(right());
    let mut lines = text.lines();
    let names: Vec<&str> = lines.next().unwrap().split(',').collect();
    assert_eq!(names.len(), 15 + 4 * 3);
    let moves = || right().iter().flat_map(|day| &day.moves);
    let rows: Vec<Vec<&str>> = lines.map(|line| line.split(',').collect()).collect();
    assert_eq!(
        rows.len(),
        moves().map(|held| held.later.len()).sum::<usize>()
    );
    assert!(rows.iter().all(|row| row.len() == names.len()));
    let first = &rows[0];
    let of = |name: &str| first[names.iter().position(|held| *held == name).unwrap()];
    let held = moves().next().unwrap();
    assert_eq!(
        [of("began"), of("first_fast"), of("furthest")],
        ["10:38", "11:38", "12:35"]
    );
    assert_eq!(of("since"), "furthest_point");
    assert_eq!(of("minutes"), "30");
    let puts = &held.later[0].options[&Options::FarPuts];
    assert_eq!(of("far_puts"), puts.options.to_string());
    assert_eq!(of("far_puts_by"), format!("{:.6}", puts.real));
}
