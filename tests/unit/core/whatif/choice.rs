use super::*;
use crate::whatif::judging::{EVERY_DAY, PLAIN, VARIANTS};
use crate::whatif::ranges::tests::days;
use crate::whatif::seen::tests::Made;

fn on(seen: &[Seen], first: i32, miss: f64) -> Vec<Seen> {
    let each = seen.iter().zip(0..).map(|(day, at)| {
        let mut day = day.clone();
        day.date = Date::from_ordinal_date(first + at / 300, (at % 300 + 1) as u16).unwrap();
        for end in day.ends.iter_mut().flatten() {
            end.miss *= miss;
        }
        day
    });
    each.collect()
}

#[test]
fn of_the_forms_that_pass_as_a_new_force_the_one_that_misses_least_is_chosen() {
    let right = days(300, |_, lively| (lively, lively), Made::liveliness);
    let twice = |_: usize, lively: f64| (2.0 * lively, 2.0 * lively);
    let wild = days(300, twice, Made::liveliness);
    let of = |form: Form, miss: f64| (form, on(&right, 2020, miss));
    let choice = choose(vec![
        of(PLAIN, 1.0),
        (EVERY_DAY, on(&wild, 2020, 0.1)),
        of(WHOLE, 0.95),
        of(VARIANTS[4], 0.90),
    ]);
    let held: Vec<bool> = choice.tried.iter().map(|tried| tried.edges_hold).collect();
    assert_eq!(held, [true, false, true, true]);
    assert_eq!(choice.chosen, Some(VARIANTS[4]));
    let report = choice.json();
    assert_eq!(report["chosen"], json!("like_60"));
    let variants = report["variants"].as_array().unwrap();
    assert_eq!(variants[0]["as_a_new_force"], Value::Null);
    assert_eq!(variants[3]["as_a_new_force"]["passes"], json!(true));
    let said = choice.says_what_each_does();
    assert_eq!(said.len(), 3);
    assert!(said[1].starts_with("whole_day beside plain_60: the miss -5.00%"));
    assert!(said[0].ends_with("not taken."), "{}", said[0]);
    let none = choose(vec![of(PLAIN, 1.0), of(WHOLE, 0.995)]);
    let report = none.json();
    assert_eq!((none.chosen, &report["chosen"]), (None, &Value::Null));
    assert_eq!(choose(vec![(PLAIN, Vec::new())]).chosen, None);
}

#[test]
fn where_whole_days_miss_least_and_like_days_as_little_the_like_ones_stand() {
    let right = days(300, |_, lively| (lively, lively), Made::liveliness);
    let chosen = |like: f64, other: f64| {
        let of = |form: Form, miss: f64| (form, on(&right, 2020, miss));
        choose(vec![
            of(PLAIN, 1.0),
            of(WHOLE, 0.9),
            of(LIKE, like),
            of(VARIANTS[4], other),
        ])
        .chosen
    };
    assert_eq!(chosen(0.904, 0.95), Some(LIKE));
    assert_eq!(chosen(0.906, 0.95), Some(WHOLE));
    assert_eq!(chosen(0.95, 0.904), Some(WHOLE));
    assert_eq!(chosen(0.904, 0.89), Some(VARIANTS[4]));
}

#[test]
fn the_forms_are_held_against_each_other_on_the_same_days_alone() {
    let right = days(60, |_, lively| (lively, lively), Made::liveliness);
    let all = on(&right, 2020, 1.0);
    let mut fewer = all[5..].to_vec();
    fewer[0].ends[2] = None;
    let choice = choose(vec![(VARIANTS[0], all), (VARIANTS[1], fewer)]);
    assert_eq!(choice.days, 54);
    assert_eq!(choice.tried[0].misses, choice.tried[1].misses);
    let of = |year: i32, by_days_left: [usize; 3]| YearOf { year, by_days_left };
    let none = [of(2021, [0; 3]), of(2022, [0; 3])];
    assert_eq!(choice.rests_on[0], of(2020, [10, 11, 33]));
    assert_eq!(choice.rests_on[1..], none);
    assert_eq!(
        choice.says_what_it_rests_on(),
        "The form was chosen on 54 days: 54 in 2020 (10 expiry days, 11 with 1 day left, 33 with \
         more), 0 in 2021 (0 expiry days, 0 with 1 day left, 0 with more), 0 in 2022 (0 expiry \
         days, 0 with 1 day left, 0 with more)."
    );
    let said = &choice.json()["rests_on"][0];
    let left = json!({"expiry_day": 10, "1_day_left": 11, "2_or_more_left": 33});
    assert_eq!(
        *said,
        json!({"year": 2020, "days": 54, "by_days_left": left})
    );
}
