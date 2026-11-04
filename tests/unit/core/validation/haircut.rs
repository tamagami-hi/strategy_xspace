use super::super::fixture::{assert_near, numbers, parsed};
use super::*;
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../fixtures/validation/haircut.json");
const TOLERANCE: f64 = 1e-9;
const RELATIVE: f64 = 1e-9;
const QUOTED_TO_TWO_PLACES: f64 = 5e-3;
const MONTHS_A_YEAR: f64 = 12.0;
const LONG_RECORD: usize = 100_000;

fn expected() -> Value {
    parsed(FIXTURE)
}

fn number(values: &Value, name: &str) -> f64 {
    values[name].as_f64().expect("a number")
}

fn assert_held(found: &Haircut, wanted: &Value, name: &str) {
    let p_value = number(wanted, "p_value");
    assert_near(found.p_value, p_value, RELATIVE * p_value, name);
    assert_near(found.sharpe, number(wanted, "sharpe"), TOLERANCE, name);
    assert_near(found.haircut, number(wanted, "haircut"), TOLERANCE, name);
}

#[test]
fn each_adjustment_of_a_family_equals_scipy_and_statsmodels() {
    let figures = expected();
    for case in ["flat", "lifted"] {
        let family = &figures[case];
        let sharpes = numbers(&family["sharpes"]);
        let sessions = family["sessions"].as_u64().expect("sessions") as usize;
        for chosen in family["chosen"].as_array().expect("the chosen") {
            let at = chosen["at"].as_u64().expect("a place") as usize;
            let found = haircuts(&sharpes, sessions, at).expect("known");
            assert_near(found.t, number(chosen, "t"), TOLERANCE, "t");
            let single = number(chosen, "single");
            assert_near(found.p_value, single, RELATIVE * single, "single");
            assert_held(&found.bonferroni, &chosen["bonferroni"], "bonferroni");
            assert_held(&found.holm, &chosen["holm"], "holm");
            assert_held(&found.bhy, &chosen["bhy"], "bhy");
        }
    }
}

#[test]
fn a_trial_that_is_not_the_smallest_p_value_is_adjusted_where_it_stands() {
    let figures = expected();
    let family = &figures["lifted"];
    let sharpes = numbers(&family["sharpes"]);
    let sessions = family["sessions"].as_u64().expect("sessions") as usize;
    let third = family["chosen"][1]["at"].as_u64().expect("a place") as usize;
    let found = haircuts(&sharpes, sessions, third).expect("known");
    assert!(found.holm.p_value < found.bonferroni.p_value);
}

#[test]
fn harvey_and_lius_example_on_two_hundred_and_forty_months_equals_scipy() {
    let figures = expected();
    let case = &figures["independent"];
    let sessions = case["sessions"].as_u64().expect("sessions") as usize;
    let sharpe = number(case, "observed");
    let t = sharpe * (sessions as f64).sqrt();
    let single = two_sided_p(t, sessions).expect("known");
    assert_near(single, number(case, "single"), RELATIVE, "single");
    let trials = case["trials"].as_f64().expect("the trials");
    let adjusted = 1.0 - (1.0 - single).powf(trials);
    let found = haircut(sharpe, sessions, adjusted).expect("known");
    assert_held(&found, case, "independent");
}

#[test]
fn a_long_record_gives_the_papers_quoted_numbers_as_its_normal_limit() {
    let t = 0.75 / MONTHS_A_YEAR.sqrt() * 240.0_f64.sqrt();
    let single = two_sided_p(t, LONG_RECORD).expect("known");
    assert_near(single, 0.0008, 5e-5, "single");
    let adjusted = 1.0 - (1.0 - single).powf(200.0);
    assert_near(adjusted, 0.15, QUOTED_TO_TWO_PLACES, "adjusted");
    let sharpe = t / (LONG_RECORD as f64).sqrt();
    let found = haircut(sharpe, LONG_RECORD, adjusted).expect("known");
    let annual = found.sharpe * (LONG_RECORD as f64).sqrt() / 240.0_f64.sqrt();
    assert_near(
        annual * MONTHS_A_YEAR.sqrt(),
        0.32,
        QUOTED_TO_TWO_PLACES,
        "held",
    );
}

#[test]
fn the_hurdle_is_harvey_liu_and_zhus() {
    assert_eq!(T_HURDLE, 3.0);
}

#[test]
fn a_p_value_of_one_leaves_nothing_of_the_sharpe() {
    let found = haircut(0.2, 68, 1.0).expect("known");
    assert_eq!(found.sharpe, 0.0);
    assert_eq!(found.haircut, 1.0);
}

#[test]
fn a_sharpe_at_or_under_zero_has_no_haircut() {
    assert_eq!(haircut(0.0, 68, 0.5), None);
    assert_eq!(haircut(-0.2, 68, 0.5), None);
    assert_eq!(haircuts(&[-0.2, 0.1], 68, 0), None);
}

#[test]
fn a_record_too_short_for_degrees_of_freedom_has_no_p_value() {
    assert_eq!(two_sided_p(2.0, 1), None);
    assert_eq!(haircuts(&[0.2, 0.1], 1, 0), None);
}

#[test]
fn a_place_outside_the_family_is_unknown() {
    assert_eq!(haircuts(&[0.2], 68, 1), None);
}

#[test]
fn a_p_value_that_is_no_probability_has_no_haircut() {
    assert_eq!(haircut(0.2, 68, 0.0), None);
    assert_eq!(haircut(0.2, 68, f64::NAN), None);
}
