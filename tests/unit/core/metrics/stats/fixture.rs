use super::drawdowns::DayPnl;
use super::excursions::Excursion;
use serde_json::Value;
use time::Date;
use time::macros::format_description;

const SERIES: &str = include_str!("../../../../fixtures/examples/metrics/series.json");
const EXPECTED: &str = include_str!("../../../../fixtures/examples/metrics/expected.json");

pub fn expected() -> Value {
    serde_json::from_str(EXPECTED).expect("the expected values are JSON")
}

pub fn series() -> Value {
    serde_json::from_str(SERIES).expect("the series is JSON")
}

pub fn iso(text: &str) -> Date {
    Date::parse(text, format_description!("[year]-[month]-[day]")).expect("an ISO date")
}

pub fn days() -> Vec<DayPnl> {
    series()["days"]
        .as_array()
        .expect("the days")
        .iter()
        .map(|day| DayPnl {
            date: iso(day["date"].as_str().expect("a date")),
            net: day["net"].as_i64().expect("a net"),
        })
        .collect()
}

pub fn net() -> Vec<i64> {
    days().iter().map(|day| day.net).collect()
}

pub fn capital() -> i64 {
    series()["capital_paise"].as_i64().expect("the capital")
}

pub fn rates() -> Vec<Option<f64>> {
    series()["days"]
        .as_array()
        .expect("the days")
        .iter()
        .map(|day| day["rate"].as_f64())
        .collect()
}

pub fn floats_named(name: &str) -> Vec<f64> {
    series()[name]
        .as_array()
        .expect("a list")
        .iter()
        .map(|value| value.as_f64().expect("a number"))
        .collect()
}

pub fn trade_nets() -> Vec<i128> {
    series()["trades"]
        .as_array()
        .expect("the trades")
        .iter()
        .map(|trade| i128::from(trade["net"].as_i64().expect("a net")))
        .collect()
}

pub fn excursions() -> Vec<Excursion> {
    series()["trades"]
        .as_array()
        .expect("the trades")
        .iter()
        .map(|trade| Excursion {
            mae: trade["mae"].as_i64().expect("a mae"),
            mfe: trade["mfe"].as_i64().expect("a mfe"),
            scale: trade["scale"].as_f64().expect("a scale"),
        })
        .collect()
}

pub fn close(actual: f64, expected: f64, tolerance: f64) -> bool {
    (actual - expected).abs() <= tolerance * expected.abs().max(f64::MIN_POSITIVE)
}

pub fn assert_reference(group: &str, key: &str, actual: Option<f64>) {
    let all = expected();
    let found = &all[group][key];
    let value = found["value"].as_f64().expect("an expected value");
    let tolerance = found["tolerance"].as_f64().expect("a tolerance");
    let actual = actual.unwrap_or_else(|| panic!("{group}.{key} came back unknown"));
    assert!(
        close(actual, value, tolerance),
        "{group}.{key}: {actual} against {value} from {} within {tolerance}",
        found["reference"]
    );
}

pub fn assert_near(actual: Option<f64>, expected: f64, tolerance: f64) {
    let actual = actual.expect("a value");
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} against {expected} within {tolerance}"
    );
}
