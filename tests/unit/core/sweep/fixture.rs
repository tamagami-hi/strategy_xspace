use serde_json::Value;

const SWEEP: &str = include_str!("../../../fixtures/examples/metrics/sweep.json");

pub fn sweep() -> Value {
    serde_json::from_str(SWEEP).expect("the sweep fixture is JSON")
}

pub fn strings(values: &Value) -> Vec<String> {
    values
        .as_array()
        .expect("a list")
        .iter()
        .map(|value| value.as_str().expect("text").to_string())
        .collect()
}
