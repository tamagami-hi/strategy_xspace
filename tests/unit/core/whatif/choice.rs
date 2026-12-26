use super::*;
use crate::whatif::judging::VARIANTS;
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
fn of_the_forms_whose_edges_hold_the_one_that_misses_least_is_chosen() {
    let right = days(300, |_, lively| (lively, lively), Made::liveliness);
    let wild = days(
        300,
        |_, lively| (2.0 * lively, 2.0 * lively),
        Made::liveliness,
    );
    let [one, two, three] = [VARIANTS[0], VARIANTS[1], VARIANTS[2]];
    let choice = choose(vec![
        (one, on(&right, 2020, 1.0)),
        (two, on(&wild, 2020, 0.1)),
        (three, on(&right, 2020, 0.9)),
    ]);
    let held: Vec<bool> = choice.tried.iter().map(|tried| tried.edges_hold).collect();
    assert_eq!(
        (held, choice.chosen),
        (vec![true, false, true], Some(three))
    );
    let report = choice.json();
    assert_eq!(report["chosen"], json!("keeps_one_size_60"));
    assert_eq!(report["variants"].as_array().unwrap().len(), 3);
    let none = choose(vec![(two, on(&wild, 2020, 0.1))]);
    assert_eq!(
        (none.chosen, none.json()["chosen"].clone()),
        (None, Value::Null)
    );
    assert_eq!(choose(vec![(one, Vec::new())]).chosen, None);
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
