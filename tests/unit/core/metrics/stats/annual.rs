use super::super::fixture::{assert_near, assert_reference, capital, days, iso, net, rates};
use super::*;

#[test]
fn sixty_eight_sessions_over_ninety_eight_days_is_the_plans_example() {
    let found = sessions_per_year(68, iso("2026-07-23"), iso("2026-10-28"));
    assert_near(found, 68.0 * 365.25 / 98.0, 1e-12);
    assert_near(found, 253.44, 0.01);
}

#[test]
fn the_series_own_calendar_gives_a() {
    let days = days();
    let found = sessions_per_year(days.len(), days[0].date, days[days.len() - 1].date);
    assert_reference("ratios", "sessions_per_year", found);
}

#[test]
fn no_sessions_or_a_reversed_range_have_no_a() {
    assert_eq!(
        sessions_per_year(0, iso("2026-07-23"), iso("2026-10-28")),
        None
    );
    assert_eq!(
        sessions_per_year(5, iso("2026-07-24"), iso("2026-07-23")),
        None
    );
}

#[test]
fn the_rate_in_force_is_deducted_per_session() {
    let found = excess_returns(&[100, -50], 1_000, &[Some(0.0365), Some(0.073)], 365.0);
    let found = found.expect("known");
    assert!(found.deducted);
    assert_near(found.values.first().copied(), 0.1 - 0.0001, 1e-15);
    assert_near(found.values.get(1).copied(), -0.05 - 0.0002, 1e-15);
}

#[test]
fn one_day_without_a_rate_deducts_nothing_on_any_day() {
    let found = excess_returns(&[100, -50], 1_000, &[Some(0.0365), None], 365.0);
    assert_eq!(
        found,
        Some(ExcessReturns {
            values: vec![0.1, -0.05],
            deducted: false
        })
    );
}

#[test]
fn no_capital_no_returns() {
    assert_eq!(excess_returns(&[100], 0, &[None], 250.0), None);
    assert_eq!(excess_returns(&[100], -5, &[None], 250.0), None);
    assert_eq!(excess_returns(&[100], 1_000, &[None], 0.0), None);
    assert_eq!(excess_returns(&[100, 5], 1_000, &[None], 250.0), None);
}

#[test]
fn the_fixture_rate_in_force_changes_on_its_date() {
    let found = excess_returns(&net(), capital(), &rates(), 250.0).expect("known");
    assert!(found.deducted);
    let first = net()[0] as f64 / capital() as f64 - 0.0525 / 250.0;
    let last = net()[67] as f64 / capital() as f64 - 0.05 / 250.0;
    assert_near(found.values.first().copied(), first, 1e-15);
    assert_near(found.values.last().copied(), last, 1e-15);
}
