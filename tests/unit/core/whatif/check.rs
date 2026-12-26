use super::*;

#[test]
fn a_check_passes_at_its_limit_and_an_unknown_number_never_passes() {
    let asked = Check {
        after: After::Close,
        on: "all_days",
        against: None,
        what: "",
        found: None,
        needed: 0.0,
        days: 3,
        by_luck: None,
        passed: false,
    };
    let least = |found| asked.clone().at_least("gain", found, 0.5);
    let most = |found| asked.clone().at_most("by_luck", found, 0.5);
    assert_eq!(
        (least(Some(0.5)).what, most(None).what),
        ("gain", "by_luck")
    );
    assert!(least(Some(0.5)).passed && !least(Some(0.49)).passed && !least(None).passed);
    assert!(most(Some(0.5)).passed && !most(Some(0.51)).passed && !most(None).passed);
    let found = most(Some(0.4));
    assert_eq!((found.found, found.needed, found.days), (Some(0.4), 0.5, 3));
}

#[test]
fn luck_wins_as_many_days_as_a_fair_coin_would() {
    let near = |found: Option<f64>, expected: f64| {
        let ratio = found.unwrap() / expected;
        assert!((ratio - 1.0).abs() < 1e-9, "{found:?} for {expected}");
    };
    near(by_luck(5, 5), 1.0 / 32.0);
    near(by_luck(60, 60), 0.5_f64.powi(60));
    near(by_luck(1, 2), 0.75);
    near(by_luck(0, 9), 1.0);
    let of_many = by_luck(1_000, 2_000).unwrap();
    assert!((0.5..0.52).contains(&of_many), "{of_many}");
    assert_eq!((by_luck(0, 0), by_luck(3, 2)), (None, None));
    for (days, needed) in [(60, 39), (108, 65), (123, 74)] {
        let share = (0..=days).find(|won| 10 * won >= 6 * days);
        let rare = (0..=days).find(|won| by_luck(*won, days).unwrap() <= 0.025);
        assert_eq!(share.max(rare), Some(needed), "of {days}");
    }
}
