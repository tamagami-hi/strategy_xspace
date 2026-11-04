use serde_json::Value;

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
