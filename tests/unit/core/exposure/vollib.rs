use crate::archive::chain::columns::Side;
use crate::archive::support::fixtures;
use crate::greeks::{Values, black76, implied_volatility};
use serde_json::Value;
use std::fs;

const CASES: usize = 60;
const GREEKS: [&str; 4] = ["delta", "gamma", "theta", "vega"];
fn cases() -> Vec<Value> {
    let path = fixtures().join("greeks/vollib.json");
    let parsed: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    parsed["cases"].as_array().unwrap().clone()
}

fn side_of(case: &Value) -> Side {
    match case["side"].as_str().unwrap() {
        "call" => Side::Call,
        _ => Side::Put,
    }
}

fn number(case: &Value, name: &str) -> f64 {
    case[name].as_f64().unwrap()
}

fn priced(case: &Value) -> Values {
    let n = |name: &str| number(case, name);
    let (forward, strike, years) = (n("forward"), n("strike"), n("years"));
    black76(side_of(case), forward, strike, years, n("rate"), n("sigma")).unwrap()
}

fn value_of(found: &Values, name: &str) -> f64 {
    match name {
        "price" => found.price,
        "delta" => found.delta,
        "gamma" => found.gamma,
        "theta" => found.theta,
        "vega" => found.vega,
        _ => found.rho,
    }
}

fn beyond(case: &Value, found: &Values, name: &str) -> bool {
    let off = (value_of(found, name) - number(case, name)).abs();
    off > number(&case["allowed"], name)
}

#[test]
fn every_greek_agrees_with_vollib_on_both_sides_and_in_the_wings() {
    let cases = cases();
    assert_eq!(cases.len(), CASES);
    for case in &cases {
        let found = priced(case);
        for name in GREEKS {
            assert!(
                !beyond(case, &found, name),
                "{name}: {} in {case}",
                value_of(&found, name)
            );
        }
    }
}

#[test]
fn iv_agrees_with_vollib_on_both_sides_and_in_the_wings() {
    for case in &cases() {
        let n = |name: &str| number(case, name);
        let (forward, strike, years) = (n("forward"), n("strike"), n("years"));
        let side = side_of(case);
        let solved = implied_volatility(side, forward, strike, years, n("rate"), n("price"));
        let solved = solved.unwrap();
        let off = (solved - n("iv")).abs();
        assert!(off <= number(&case["allowed"], "iv"), "{solved} in {case}");
    }
}

#[test]
fn in_f64_no_price_and_no_rho_loses_digits_to_a_subtraction() {
    let found: Vec<String> = cases()
        .iter()
        .filter(|case| {
            ["price", "rho"]
                .iter()
                .any(|name| beyond(case, &priced(case), name))
        })
        .map(|case| format!("{} {}", case["side"], number(case, "strike")))
        .collect();
    assert_eq!(found, Vec::<String>::new());
}
