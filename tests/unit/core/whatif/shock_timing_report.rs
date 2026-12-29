use super::*;
use time::Date;

const NOISE: f64 = 0.1;

fn cooled(mean: f64) -> Cooled {
    let paths = 50.0;
    Cooled {
        paths,
        sum: paths * mean,
        squares: paths * (mean * mean + NOISE * NOISE),
    }
}

fn day(year: i32, at: u16, other_half_less: f64) -> TimingSeen {
    let mean = -0.02 + 0.001 * f64::from(at % 5);
    let fallen = AfterAShock {
        cooled: [
            [cooled(mean), cooled(mean)],
            [cooled(mean + other_half_less), Cooled::default()],
        ],
        of_one_day: Cooled::default(),
        real: None,
    };
    let risen = AfterAShock {
        cooled: [[cooled(mean), Cooled::default()]; 2],
        ..fallen
    };
    TimingSeen {
        date: Date::from_ordinal_date(year, 1 + at).unwrap(),
        days_left: usize::from(at % 3),
        ways: [fallen, risen],
    }
}

fn told(other_half_less: impl Fn(u16) -> f64) -> Value {
    let days: Vec<TimingSeen> = (0..60)
        .map(|at| day(2021, at, other_half_less(at)))
        .collect();
    timing_json(&days)
}

#[test]
fn shocks_apart_cool_unlike_only_if_the_days_agree_and_the_size_counts() {
    let unlike = told(|_| 0.06);
    assert_eq!(unlike["ways"]["after_a_fall"]["they_cool_unlike"], true);
    assert_eq!(unlike["ways"]["after_a_rise"]["they_cool_unlike"], false);
    assert_eq!(unlike["the_idea_is_dropped"], false);
    let below = told(|_| -0.06);
    assert_eq!(below["the_idea_is_dropped"], false);
    let small = told(|_| 0.01);
    let gained = &small["ways"]["after_a_fall"]["other_half_less_same_half"];
    assert_eq!(gained["above_nothing_in_so_many_redraws"], 1.0);
    assert_eq!(small["the_idea_is_dropped"], true);
    let torn = told(|at| if at % 2 == 0 { 0.3 } else { -0.3 });
    assert_eq!(torn["the_idea_is_dropped"], true);
}

#[test]
fn only_the_years_the_form_was_chosen_on_are_read() {
    let days = [day(2019, 1, 0.5), day(2021, 2, 0.1), day(2023, 3, 0.5)];
    let told = timing_json(&days);
    assert_eq!(told["days"], 1);
    let fall = &told["ways"]["after_a_fall"]["other_half_less_same_half"];
    assert!((fall["mean"].as_f64().unwrap() - 0.1).abs() < 1e-12);
    let none = timing_json(&days[2..]);
    assert_eq!(none["days"], 0);
    assert_eq!(none["the_idea_is_dropped"], Value::Null);
}
