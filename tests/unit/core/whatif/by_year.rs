use super::*;
use crate::whatif::ranges::tests::days;
use crate::whatif::seen::tests::Made;
use time::macros::date;

#[test]
fn each_year_tells_its_own_days_beyond_the_paths_on_either_side_and_every_day_once() {
    let made = days(40, |_, lively| (lively, lively), Made::liveliness);
    let stands = |under: usize| Stands {
        under,
        alike: 0,
        of: 1_000,
    };
    let of = |(at, day): (usize, Seen)| {
        let years = [date!(2021 - 03 - 04), date!(2023 - 03 - 03)];
        let mut whole = [stands(500); WHOLE.len()];
        whole[4] = stands([10, 990, 49, 50][at % 4]);
        Seen {
            date: years[usize::from(at >= 24)],
            whole,
            ..day
        }
    };
    let made: Vec<Seen> = made.into_iter().enumerate().map(of).collect();
    let told = years_json(&made);
    assert_eq!(told["2021"]["days"], json!(24));
    assert_eq!(told["2021"]["size"], json!({"below": 12, "above": 6}));
    assert_eq!(told["2023"]["size"], json!({"below": 8, "above": 4}));
    assert_eq!(told["2023"]["range"], json!({"below": 0, "above": 0}));
    assert_eq!(told.as_object().unwrap().len(), 2);
}
