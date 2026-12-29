use super::*;
use crate::whatif::given_seen::tests::{day_number, hour};
use crate::whatif::shares::HEAVIEST;

fn days(count: usize, size: impl Fn(usize) -> f64) -> Vec<(Date, HourHeld)> {
    let each = (0..count).map(|at| (day_number(at), hour(at, size(at), 1).unwrap()));
    each.collect()
}

fn told(days: &[(Date, HourHeld)], places: usize) -> [f64; 2] {
    let of = |place: usize| Hours {
        place,
        days: days.iter().map(|(date, hour)| (*date, hour)).collect(),
    };
    let places: Vec<Hours<'_>> = (0..places).map(of).collect();
    let told = a_right_tool_holds(&places);
    ["if_a_day_stands_alike_for_all", "if_each_stands_by_itself"]
        .map(|name| told[name].as_f64().unwrap())
}

#[test]
fn a_right_tool_holds_one_place_nearly_always_and_five_the_less_the_more_they_differ() {
    let large_on_each_fifth = |at: usize| if at.is_multiple_of(5) { 2.0 } else { 1.99 };
    let days = days(1_000, large_on_each_fifth);
    let [one, _] = told(&days, 1);
    let [alike, each] = told(&days, HEAVIEST);
    assert!(one > 0.75, "{one}");
    assert!(
        (one - alike).abs() < 0.03,
        "one draw is one place: {one} {alike}"
    );
    assert!(
        (each - one.powi(HEAVIEST as i32)).abs() < 0.06,
        "{each} {one}"
    );
}

#[test]
fn with_few_days_luck_alone_breaks_a_range_of_fixed_width() {
    let one = |days: &[(Date, HourHeld)]| told(days, 1)[0];
    assert_eq!(
        one(&days(100, |_| 0.5)),
        0.0,
        "no large hour at all holds nothing"
    );
    let large = |count| days(count, |_| -3.0);
    let (many, few) = (one(&large(4_000)), one(&large(100)));
    assert!(many > 0.99 && few < 0.8, "{many} {few}");
}

#[test]
fn a_place_without_a_day_says_nothing() {
    let nobody = Hours {
        place: 0,
        days: Vec::new(),
    };
    assert!(a_right_tool_holds(&[nobody]).is_null());
}
