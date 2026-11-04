use super::super::cscv::cscv;
use super::super::fixture::{assert_near, parsed, series};
use super::*;
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../fixtures/validation/cscv.json");
const TOLERANCE: f64 = 1e-9;

fn number(values: &Value, name: &str) -> f64 {
    values[name].as_f64().expect("a number")
}

fn selection(in_sample: f64, out_of_sample: f64) -> Selection {
    Selection {
        in_sample,
        out_of_sample,
        logit: 0.0,
    }
}

#[test]
fn every_group_count_equals_scipys_regression_and_the_share_of_losses() {
    let figures = parsed(FIXTURE);
    let trials = series();
    for case in figures["cases"].as_array().expect("the cases") {
        let groups = case["groups"].as_u64().expect("the groups") as usize;
        let selections = cscv(&trials, groups).expect("known").selections;
        let found = degradation(&selections).expect("known");
        assert_near(found.slope, number(case, "slope"), TOLERANCE, "slope");
        let intercept = number(case, "intercept");
        assert_near(found.intercept, intercept, TOLERANCE, "intercept");
        let inside = number(case, "in_sample_mean");
        assert_near(found.in_sample_mean, inside, TOLERANCE, "in-sample");
        let outside = number(case, "out_of_sample_mean");
        assert_near(
            found.out_of_sample_mean,
            outside,
            TOLERANCE,
            "out-of-sample",
        );
        let loss = loss_probability(&selections).expect("known");
        assert_near(loss, number(case, "loss"), TOLERANCE, "loss");
    }
}

#[test]
fn a_line_through_its_own_points_gives_its_slope_and_intercept() {
    let points = [
        selection(1.0, 0.5),
        selection(2.0, 0.0),
        selection(3.0, -0.5),
    ];
    let found = degradation(&points).expect("known");
    assert_near(found.slope, -0.5, TOLERANCE, "slope");
    assert_near(found.intercept, 1.0, TOLERANCE, "intercept");
}

#[test]
fn a_loss_is_below_zero_and_never_at_it() {
    let points = [
        selection(1.0, 0.0),
        selection(1.0, -0.1),
        selection(1.0, 0.1),
    ];
    let loss = loss_probability(&points).expect("known");
    assert_near(loss, 1.0 / 3.0, TOLERANCE, "one of three");
}

#[test]
fn selections_of_one_in_sample_value_have_no_slope() {
    let points = [selection(1.0, 0.5), selection(1.0, 0.0)];
    assert_eq!(degradation(&points), None);
}

#[test]
fn no_selection_has_no_figure() {
    assert_eq!(degradation(&[]), None);
    assert_eq!(degradation(&[selection(1.0, 0.5)]), None);
    assert_eq!(loss_probability(&[]), None);
}
