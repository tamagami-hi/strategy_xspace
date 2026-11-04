use crate::archive::layout::parse_date;
use serde_json::Value;
use time::Date;

const SERIES: &str = include_str!("../../../fixtures/validation/series.json");

pub fn parsed(text: &str) -> Value {
    serde_json::from_str(text).expect("the fixture is JSON")
}

pub fn numbers(list: &Value) -> Vec<f64> {
    let items = list.as_array().expect("a list");
    let number = |one: &Value| one.as_f64().expect("a number");
    items.iter().map(number).collect()
}

pub fn series() -> Vec<Vec<f64>> {
    let trials = parsed(SERIES)["trials"].clone();
    let trials = trials.as_array().expect("the trials").clone();
    trials.iter().map(numbers).collect()
}

pub fn assert_near(found: f64, wanted: f64, tolerance: f64, name: &str) {
    assert!(
        (found - wanted).abs() <= tolerance,
        "{name}: {found} against {wanted}"
    );
}

pub fn dates() -> Vec<Date> {
    let days = parsed(SERIES)["dates"].clone();
    let days = days.as_array().expect("the dates").clone();
    let day = |one: &Value| parse_date(one.as_str().expect("a date")).expect("an ISO date");
    days.iter().map(day).collect()
}
