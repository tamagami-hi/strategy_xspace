use super::super::fixture::{strings, sweep};
use super::*;

const PLENTY: usize = 1_000;

fn declared() -> Vec<Declared<String>> {
    let all = sweep();
    all["grid"]["declared"]
        .as_array()
        .expect("declared")
        .iter()
        .map(|parameter| Declared {
            name: parameter["name"].as_str().expect("a name").to_string(),
            values: strings(&parameter["values"]),
        })
        .collect()
}

fn one(name: &str, values: &[i32]) -> Declared<i32> {
    Declared {
        name: name.to_string(),
        values: values.to_vec(),
    }
}

fn combination(pairs: &[(&str, &str)]) -> Combination<String> {
    pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

#[test]
fn the_grid_is_itertools_product() {
    let all = sweep();
    let wanted: Vec<Combination<String>> = all["grid"]["grid"]
        .as_array()
        .expect("the grid")
        .iter()
        .map(|row| {
            row.as_object()
                .expect("a combination")
                .iter()
                .map(|(name, value)| (name.clone(), value.as_str().expect("text").to_string()))
                .collect()
        })
        .collect();
    assert_eq!(grid(&declared(), PLENTY), Ok(wanted));
}

#[test]
fn the_first_declared_parameter_changes_slowest() {
    let found = grid(&declared(), PLENTY).expect("a grid");
    let first = combination(&[("entry", "09:20:00"), ("sl_pct", "15"), ("target", "1.5")]);
    let second = combination(&[("entry", "09:20:00"), ("sl_pct", "15"), ("target", "2")]);
    assert_eq!(found[0], first);
    assert_eq!(found[1], second);
}

#[test]
fn the_combinations_are_the_product_of_the_counts() {
    assert_eq!(combinations(&declared()), Ok(24));
}

#[test]
fn nothing_to_vary_is_refused() {
    let none: [Declared<i32>; 0] = [];
    assert_eq!(combinations(&none), Err(SweepError::NoParameters));
    assert_eq!(grid(&none, PLENTY), Err(SweepError::NoParameters));
    assert_eq!(
        combinations(&[one("sl", &[])]),
        Err(SweepError::NoValues("sl".to_string()))
    );
}

#[test]
fn a_repeated_value_is_refused() {
    assert_eq!(
        combinations(&[one("sl", &[10, 20, 10])]),
        Err(SweepError::RepeatedValue("sl".to_string()))
    );
}

#[test]
fn a_grid_above_the_limit_is_refused_before_it_is_built() {
    assert_eq!(
        grid(&declared(), 23),
        Err(SweepError::TooMany {
            found: 24,
            limit: 23
        })
    );
    assert_eq!(grid(&declared(), 24).map(|found| found.len()), Ok(24));
}

#[test]
fn a_product_past_counting_stays_refused() {
    let wide: Vec<Declared<i32>> = (0..130)
        .map(|place| one(&format!("p{place}"), &[0, 1]))
        .collect();
    assert_eq!(combinations(&wide), Ok(u128::MAX));
    assert_eq!(
        grid(&wide, PLENTY),
        Err(SweepError::TooMany {
            found: u128::MAX,
            limit: PLENTY
        })
    );
}

#[test]
fn a_sweep_naming_an_undeclared_parameter_is_refused() {
    let names = ["sl_pct".to_string(), "nope".to_string()];
    assert_eq!(
        select(&declared(), &names),
        Err(SweepError::Undeclared("nope".to_string()))
    );
}

#[test]
fn the_named_parameters_keep_their_declared_order() {
    let names = ["target".to_string(), "entry".to_string()];
    let found = select(&declared(), &names).expect("declared");
    let order: Vec<&str> = found.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(order, vec!["entry", "target"]);
}
