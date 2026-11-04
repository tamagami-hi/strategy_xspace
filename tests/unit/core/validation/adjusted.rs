use super::*;
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../fixtures/validation/adjusted.json");
const TOLERANCE: f64 = 1e-12;
const FIVE_PERCENT: f64 = 0.05;

type Method = fn(&[f64]) -> Option<Vec<f64>>;

const METHODS: [(&str, Method); 4] = [
    ("bonferroni", bonferroni),
    ("holm", holm),
    ("benjamini_hochberg", benjamini_hochberg),
    ("benjamini_yekutieli", benjamini_yekutieli),
];

fn numbers(list: &Value) -> Vec<f64> {
    let items = list.as_array().expect("a list");
    items
        .iter()
        .map(|one| one.as_f64().expect("a number"))
        .collect()
}

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("the fixture is JSON")
}

fn kept(adjusted: &[f64]) -> usize {
    adjusted.iter().filter(|p| **p <= FIVE_PERCENT).count()
}

#[test]
fn every_adjustment_equals_statsmodels_on_every_fixed_series() {
    let cases = fixture();
    for (case, values) in cases.as_object().expect("the cases") {
        let p_values = numbers(&values["p_values"]);
        for (name, method) in METHODS {
            let found = method(&p_values).expect("known p-values");
            let wanted = numbers(&values["adjusted"][name]);
            assert_eq!(found.len(), wanted.len(), "{case} {name}");
            for (place, (one, other)) in found.iter().zip(&wanted).enumerate() {
                assert!(
                    (one - other).abs() <= TOLERANCE,
                    "{case} {name} at {place}: {one} against {other}"
                );
            }
        }
    }
}

#[test]
fn harvey_and_lius_example_keeps_one_two_and_four_at_five_percent() {
    let p_values = numbers(&fixture()["harvey_liu"]["p_values"]);
    assert_eq!(kept(&bonferroni(&p_values).expect("known")), 1);
    assert_eq!(kept(&holm(&p_values).expect("known")), 2);
    assert_eq!(kept(&benjamini_yekutieli(&p_values).expect("known")), 4);
}

#[test]
fn an_adjusted_p_value_stays_beside_the_trial_it_belongs_to() {
    let found = holm(&[0.5, 0.01, 0.02]).expect("known");
    assert!((found[1] - 0.03).abs() <= TOLERANCE, "{found:?}");
    assert!((found[2] - 0.04).abs() <= TOLERANCE, "{found:?}");
    assert!((found[0] - 0.5).abs() <= TOLERANCE, "{found:?}");
}

#[test]
fn no_adjusted_p_value_passes_one() {
    for (name, method) in METHODS {
        let found = method(&[0.9, 0.8, 0.95]).expect("known");
        assert!(found.iter().all(|p| *p <= 1.0), "{name}: {found:?}");
    }
}

#[test]
fn an_unknown_or_impossible_p_value_leaves_every_adjustment_unknown() {
    for (name, method) in METHODS {
        for broken in [f64::NAN, -0.1, 1.5, f64::INFINITY] {
            assert_eq!(method(&[0.1, broken]), None, "{name} {broken}");
        }
        assert_eq!(method(&[]), None, "{name} over nothing");
    }
}
