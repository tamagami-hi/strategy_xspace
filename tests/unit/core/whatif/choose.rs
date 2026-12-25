use super::*;
use crate::whatif::errors::{Distance, Hour, Row};
use crate::whatif::form::{Group, Key, Way};
use crate::whatif::judge::Missed;
use crate::whatif::made::weekdays;
use time::macros::date;

fn day(at: usize, days_left: usize, errors: impl Fn(Form) -> f64) -> DayErrors {
    let group = match days_left {
        0 => Group::ExpiryDay,
        1 => Group::OneLeft,
        _ => Group::More,
    };
    let row = |after, distance, scale: f64| Row {
        key: Key {
            after,
            group,
            way: Way::Fall,
        },
        hour: Hour::Morning,
        distance,
        settled: false,
        options: 2,
        errors: [9.0, 9.0]
            .into_iter()
            .chain(Form::all().map(&errors))
            .map(|error| 2.0 * scale * error)
            .collect(),
    };
    DayErrors {
        gaps: [None; 2],
        date: weekdays(date!(2020 - 01 - 01), at + 1)[at],
        days_left,
        vix: 12.0,
        largest: [0.0; 2],
        rows: vec![
            row(After::Sixty, Distance::Near, 1.0),
            row(After::Close, Distance::Far, 1.0),
            row(After::Five, Distance::Near, 50.0),
            row(After::Close, Distance::Beyond, 70.0),
        ],
        fast: Vec::new(),
        missed: Missed::new(),
    }
}

fn form(name: &str) -> Form {
    Form::all().find(|form| form.name() == name).unwrap()
}

#[test]
fn the_form_with_the_least_errors_at_an_hour_and_the_close_is_chosen_among_one_dials() {
    let errors = |form: Form| match form.name() {
        "b_one" => 1.0,
        "a_one" => 1.5,
        _ => 1.2,
    };
    let days: Vec<DayErrors> = (0..20).map(|at| day(at, at % 2, errors)).collect();
    let choice = choose(&days, 200).unwrap();
    assert_eq!((choice.form, choice.days), (form("b_one"), 20));
    let total = |name| {
        let tried = choice.tried.iter().find(|tried| tried.form == form(name));
        tried.unwrap().total
    };
    assert!((total("b_one") - 40.0).abs() < 1e-9);
    assert!((total("a_one") - 60.0).abs() < 1e-9);
}

#[test]
fn two_dials_are_taken_over_one_only_when_the_gain_is_no_luck() {
    let steady = |form: Form| match form.name() {
        "a_grows" => 0.9,
        _ => 1.0,
    };
    let days: Vec<DayErrors> = (0..20).map(|at| day(at, 1, steady)).collect();
    let choice = choose(&days, 200).unwrap();
    assert_eq!(choice.form, form("a_grows"));
    let grows = choice.tried.iter().find(|t| t.form == form("a_grows"));
    assert_eq!(grows.unwrap().kept, Some(1.0));
    let lucky: Vec<DayErrors> = (0..20)
        .map(|at| {
            day(at, 1, move |form| match (form.name(), at) {
                ("a_grows", 0) => 0.2,
                ("a_grows", _) => 1.02,
                ("b_calm_nervous", at) if at % 3 > 0 => 0.97,
                _ => 1.0,
            })
        })
        .collect();
    let choice = choose(&lucky, 400).unwrap();
    assert_eq!(choice.form, form("b_calm_nervous"));
    let grows = choice.tried.iter().find(|t| t.form == form("a_grows"));
    assert!(grows.unwrap().kept.unwrap() < KEPT_FROM);
}

#[test]
fn a_day_with_two_or_more_left_chooses_nothing() {
    let far = |form: Form| if form.name() == "a_one" { 0.1 } else { 5.0 };
    let near = |form: Form| if form.name() == "b_one" { 1.0 } else { 2.0 };
    let days: Vec<DayErrors> = (0..10)
        .map(|at| match at % 2 {
            0 => day(at, 3, far),
            _ => day(at, 1, near),
        })
        .collect();
    let choice = choose(&days, 100).unwrap();
    assert_eq!((choice.form, choice.days), (form("b_one"), 5));
    assert_eq!(choose(&days[..1], 100), None);
}
