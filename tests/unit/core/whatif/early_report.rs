use super::*;
use crate::whatif::size::InParts;
use time::{Date, Duration};

const HALF: f64 = 0.375;

fn day(date: Date, came: impl Fn(usize) -> f64) -> Vec<EarlySeen> {
    let told = InParts {
        rest: 0.1,
        today: 1.0,
    };
    let seen = STARTS.map(|at| EarlySeen {
        date,
        at,
        came: came(at) + 0.1,
        told,
    });
    seen.into()
}

fn year(of: i32, days: usize, came: impl Fn(usize, usize) -> f64) -> Vec<EarlySeen> {
    let first = Date::from_ordinal_date(of, 40).unwrap();
    let each = (0..days).map(|place| {
        let date = first + Duration::days(place as i64);
        day(date, |at| came(place, at))
    });
    each.flatten().collect()
}

fn by(weight: Weight) -> impl Fn(usize, usize) -> f64 {
    move |place, at| weight.share(at) + 0.02 * (place % 3) as f64
}

fn near(value: &Value, expected: f64) -> bool {
    (value.as_f64().unwrap() - expected).abs() < 1e-9
}

const HELD_15: Weight = Weight::Held(15.0);

fn by_15() -> impl Fn(usize, usize) -> f64 {
    by(HELD_15)
}

#[test]
fn a_year_takes_the_share_that_missed_least_on_the_days_before_it_and_not_on_its_own() {
    let mut seen = year(2019, 30, by(Weight::Held(60.0)));
    seen.extend(year(2020, 60, by(HELD_15)));
    seen.extend(year(2021, 40, by(Weight::AsItIs)));
    let report = early_json(&seen).unwrap();
    let years = report["years"].as_array().unwrap();
    let told: Vec<_> = years
        .iter()
        .map(|year| (&year["year"], &year["days"], &year["chosen"]))
        .collect();
    let [first, second] = ["held_back_by_60", "held_back_by_15"].map(|name| json!(name));
    assert_eq!(
        told,
        [
            (&json!(2020), &json!(60), &first),
            (&json!(2021), &json!(40), &second),
        ]
    );
    assert_eq!(report["judged_days"], json!(100));
    assert_eq!(
        years[1]["miss"]["chosen"],
        years[1]["miss"]["held_back_by_15"]
    );
    assert_eq!(
        years[0]["miss"]["chosen"],
        years[0]["miss"]["held_back_by_60"]
    );
    let nothing_before = early_json(&year(2020, 30, by(HELD_15)));
    assert_eq!(nothing_before, None);
}

#[test]
fn a_day_s_miss_is_the_mean_of_its_three_first_starts_without_a_sign() {
    let mut seen = year(2019, 2, by(HELD_15));
    let came = |_: usize, at: usize| match at {
        5 => 1.5,
        10 => 0.4,
        15 => 1.3,
        _ => 9.0,
    };
    seen.extend(year(2020, 1, came));
    seen.truncate(18);
    let report = early_json(&seen).unwrap();
    let miss = &report["years"][0]["miss"];
    assert!(near(&miss["as_it_is"], (0.5 + 0.6 + 0.3) / 3.0), "{miss}");
    assert!(near(&miss["nothing"], (1.5 + 0.4 + 1.3) / 3.0), "{miss}");
    let shares = [5, 10, 15].map(|at| HELD_15.share(at));
    let expected = (1.5 - shares[0]) + (shares[1] - 0.4).abs() + (1.3 - shares[2]).abs();
    assert!(near(&miss["chosen"], expected / 3.0), "{miss}");
    let start = &report["starts"][1];
    assert_eq!(start["start"], json!("09:25"));
    assert!(near(&start["miss"]["as_it_is"], 0.6) && near(&start["leans"]["as_it_is"], -0.6));
    assert!(near(
        &report["starts"][0]["shares"]["held_back_by_15"],
        HALF
    ));
    assert!(near(&report["starts"][5]["miss"]["as_it_is"], 8.0));
    assert_eq!(
        report["judged_together_at"],
        json!(["09:20", "09:25", "09:30"])
    );
}

#[test]
fn it_passes_when_the_chosen_share_misses_less_surely_in_most_years_and_nowhere_more() {
    let held = |year_of: i32| year(year_of, 40, by(HELD_15));
    let good: Vec<EarlySeen> = (2019..2023).flat_map(held).collect();
    let report = early_json(&good).unwrap();
    assert_eq!(report["passes"], json!(true), "{report:?}");
    assert_eq!(report["years_with_a_smaller_miss"], json!(3));
    assert_eq!(report["worse_by_more_than_0_5_in_100_at"], json!([]));

    let turned = [2019, 2020].into_iter().flat_map(held);
    let small = |year_of: i32| year(year_of, 4, by(Weight::AsItIs));
    let few_years: Vec<EarlySeen> = turned
        .chain([2021, 2022].into_iter().flat_map(small))
        .collect();
    let report = early_json(&few_years).unwrap();
    assert_eq!(
        report["chosen_beside_as_it_is"]["passes"],
        json!(true),
        "{report:?}"
    );
    assert_eq!(
        (&report["years_with_a_smaller_miss"], &report["passes"]),
        (&json!(1), &json!(false))
    );

    let worse_at_35 = |year_of: i32| {
        year(year_of, 40, |place, at| match at {
            20 => 1.0,
            _ => by(HELD_15)(place, at),
        })
    };
    let one_start: Vec<EarlySeen> = (2019..2023).flat_map(worse_at_35).collect();
    let report = early_json(&one_start).unwrap();
    assert_eq!(report["worse_by_more_than_0_5_in_100_at"], json!(["09:35"]));
    assert_eq!(report["passes"], json!(false));

    let one_more = |by: f64| {
        let first = year(2019, 40, by_15());
        let short = 1.0 - HELD_15.share(20);
        let second = year(2020, 40, move |place, at| match at {
            20 => 1.0 + short / by,
            _ => by_15()(place, at),
        });
        early_json(&[first, second].concat()).unwrap()
    };
    let (too_much, allowed) = (one_more(0.006), one_more(0.004));
    assert_eq!(
        too_much["worse_by_more_than_0_5_in_100_at"],
        json!(["09:35"])
    );
    assert_eq!([&too_much["passes"], &allowed["passes"]], [false, true]);
}

#[test]
fn a_miss_less_than_one_in_a_hundred_smaller_does_not_pass() {
    let less = |by: f64| {
        let second = move |_: usize, at: usize| match at {
            30 => 1.0,
            _ => 1.0 - (1.0 - HELD_15.share(at)) / by,
        };
        let days = [year(2019, 40, by_15()), year(2020, 40, second)];
        early_json(&days.concat()).unwrap()
    };
    let (little, enough) = (less(0.009), less(0.011));
    for report in [&little, &enough] {
        assert_eq!(report["years_with_a_smaller_miss"], json!(1));
        assert_eq!(report["worse_by_more_than_0_5_in_100_at"], json!([]));
    }
    assert_eq!([&little["passes"], &enough["passes"]], [false, true]);
}

#[test]
fn a_day_that_lacks_a_start_is_left_out_and_counted() {
    let mut seen = year(2019, 20, by(HELD_15));
    seen.extend(year(2020, 20, by(HELD_15)));
    let whole = early_json(&seen).unwrap();
    let first_of_2020 = seen
        .iter()
        .position(|seen| seen.date.year() == 2020)
        .unwrap();
    seen.remove(first_of_2020);
    let report = early_json(&seen).unwrap();
    assert_eq!(whole["days_without_every_start"], json!(0));
    assert_eq!(report["days_without_every_start"], json!(1));
    assert_eq!(
        [&whole["judged_days"], &report["judged_days"]],
        [&json!(20), &json!(19)]
    );
}
