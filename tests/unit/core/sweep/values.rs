use super::super::fixture::{strings, sweep};
use super::*;

const PLENTY: usize = 1_000;

fn texts(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[test]
fn every_expansion_matches_python_decimal() {
    let all = sweep();
    for case in all["expansions"].as_array().expect("cases") {
        let text = |key: &str| case[key].as_str().expect("text");
        let found = expand_range(text("from"), text("to"), text("step"), PLENTY);
        assert_eq!(found, Ok(strings(&case["values"])), "{case}");
    }
}

#[test]
fn the_spec_example_gives_six_values() {
    let found = expand_range("15", "40", "5", PLENTY);
    assert_eq!(found, Ok(texts(&["15", "20", "25", "30", "35", "40"])));
}

#[test]
fn a_binary_float_would_miss_the_last_step() {
    let found = expand_range("0.1", "0.3", "0.1", PLENTY);
    assert_eq!(found, Ok(texts(&["0.1", "0.2", "0.3"])));
}

#[test]
fn the_last_value_stays_at_or_below_to() {
    let found = expand_range("1", "2", "0.3", PLENTY);
    assert_eq!(found, Ok(texts(&["1", "1.3", "1.6", "1.9"])));
}

#[test]
fn zero_has_one_spelling_across_the_sign() {
    let found = expand_range("-0.5", "0.5", "0.5", PLENTY);
    assert_eq!(found, Ok(texts(&["-0.5", "0", "0.5"])));
}

#[test]
fn a_range_of_one_value_is_kept() {
    assert_eq!(expand_range("7", "7", "1", PLENTY), Ok(texts(&["7"])));
}

#[test]
fn reversed_bounds_and_a_flat_step_are_refused() {
    assert_eq!(
        expand_range("5", "4", "1", PLENTY),
        Err(SweepError::FromAboveTo)
    );
    assert_eq!(
        expand_range("1", "5", "0", PLENTY),
        Err(SweepError::StepNotPositive)
    );
    assert_eq!(
        expand_range("1", "5", "-1", PLENTY),
        Err(SweepError::StepNotPositive)
    );
}

#[test]
fn only_a_plain_decimal_is_read() {
    for text in ["", "-", ".5", "5.", "+5", "1e2", "1.2.3", "ab", "1 "] {
        assert_eq!(
            expand_range(text, "9", "1", PLENTY),
            Err(SweepError::NotDecimal(text.to_string())),
            "{text:?}"
        );
    }
}

#[test]
fn more_values_than_the_limit_are_refused_before_any_is_made() {
    let found = expand_range("0", "1000000000000", "1", 3);
    assert_eq!(
        found,
        Err(SweepError::TooMany {
            found: 1_000_000_000_001,
            limit: 3
        })
    );
}

#[test]
fn numbers_past_exact_arithmetic_are_refused() {
    let huge = "9".repeat(50);
    assert_eq!(
        expand_range(&huge, &huge, "1", PLENTY),
        Err(SweepError::TooPrecise)
    );
    let fine = format!("0.{}1", "0".repeat(50));
    assert_eq!(
        expand_range(&fine, "1", "1", PLENTY),
        Err(SweepError::TooPrecise)
    );
}
