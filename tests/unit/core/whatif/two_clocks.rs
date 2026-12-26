use super::*;
use crate::whatif::decay::Cells;
use crate::whatif::decay::tests::{decays, market, true_market};
use crate::whatif::judge::Missed;
use time::macros::date;

const M: usize = 0;
const K: usize = 1;

fn day(date: Date, errors: f64, clock: f64) -> DecayOfDay {
    let sums = Sums {
        time_value: 50.0,
        errors: [errors, 2.0 * errors],
        clock: [clock, clock],
        ..Sums::default()
    };
    DecayOfDay {
        date,
        days_left: 0,
        parts: Cells::from([((Part::Morning, Strikes::AtTheMoney), sums)]),
        with_drift: Cells::new(),
        still_hours: Cells::new(),
        bent: Cells::new(),
        on_the_same: Cells::new(),
        missed: Missed::new(),
    }
}

fn morning(found: &[Compared]) -> &Compared {
    let of = |part: &&Compared| (part.part, part.strikes) == (Part::Morning, Strikes::AtTheMoney);
    found.iter().find(of).unwrap()
}

fn days_of(year: i32, errors: impl Fn(usize) -> f64, clock: f64) -> Vec<DecayOfDay> {
    let first = Date::from_ordinal_date(year, 1).unwrap();
    let dates = std::iter::successors(Some(first), |date| date.next_day());
    dates
        .take(40)
        .enumerate()
        .map(|(at, date)| day(date, errors(at), clock))
        .collect()
}

#[test]
fn two_clocks_are_held_against_each_other_day_by_day_on_the_days_both_have() {
    let (old, first, second) = (
        date!(2023 - 01 - 05),
        date!(2025 - 01 - 02),
        date!(2025 - 01 - 09),
    );
    let chosen = [
        day(old, 1.0, 10.0),
        day(first, 1.0, 12.0),
        day(second, -3.0, 12.0),
        day(date!(2025 - 01 - 16), 9.0, 12.0),
    ];
    let alike = [
        day(old, 1.0, 10.0),
        day(first, 3.0, 10.0),
        day(second, -1.0, 10.0),
        day(date!(2025 - 01 - 23), 9.0, 10.0),
    ];
    let found = compared(&chosen, &alike, M, 200);
    assert_eq!(found.len(), (4 + 2) * 2);
    let part = morning(&found);
    assert_eq!((part.days, part.days_apart), (3, 2));
    let less = part.miss_less_by.unwrap();
    assert!((less - (1.0 - (1.0 + 9.0) / (9.0 + 1.0))).abs() < 1e-12);
    let [low, high] = part.range.unwrap();
    assert!((low - (1.0 - 9.0)).abs() < 1e-12, "the second day alone");
    assert!((high - (1.0 - 1.0 / 9.0)).abs() < 1e-12, "the first alone");
    assert_eq!(part.against, Against::NotKnown);
    let expected = [
        YearOfBoth {
            year: 2023,
            days: 1,
            days_apart: 0,
            off_by: [Some(0.1), Some(0.1)],
        },
        YearOfBoth {
            year: 2025,
            days: 2,
            days_apart: 2,
            off_by: [Some(-2.0 / 24.0), Some(2.0 / 20.0)],
        },
    ];
    assert_eq!(part.years, expected);
    let by_k = compared(&chosen, &alike, K, 200);
    assert_eq!(morning(&by_k).years[0].off_by, [Some(0.2), Some(0.2)]);
    let others = found.iter().filter(|part| part.days == 0);
    assert_eq!(others.clone().count(), found.len() - 1);
    for part in others {
        assert_eq!((part.miss_less_by, part.range), (None, None));
        assert_eq!(part.against, Against::NotKnown);
    }
}

#[test]
fn a_clock_is_nearer_or_further_only_where_the_range_leaves_nothing_out() {
    let wiggle = |at: usize| f64::from((at % 5) as u32) - 2.0;
    let right = days_of(2025, wiggle, 12.0);
    let wrong = days_of(2025, |at| wiggle(at) - 3.0, 9.0);
    let near = days_of(2025, |at| wiggle(at) - 0.1, 11.9);
    let against = |chosen: &[DecayOfDay], alike: &[DecayOfDay]| {
        let found = compared(chosen, alike, M, 400);
        let part = morning(&found);
        (part.against, part.days_apart, part.miss_less_by.is_some())
    };
    assert_eq!(against(&right, &wrong), (Against::Nearer, 40, true));
    assert_eq!(against(&wrong, &right), (Against::Further, 40, true));
    assert_eq!(against(&right, &near), (Against::NotKnown, 40, true));
    assert_eq!(against(&right, &right), (Against::NotKnown, 0, false));
    let more = days_of(2023, wiggle, 12.0);
    let with = |days: &[DecayOfDay]| [more.clone(), days.to_vec()].concat();
    let alone = compared(&right, &wrong, M, 400);
    let longer = compared(&with(&right), &with(&wrong), M, 400);
    let (alone, longer) = (morning(&alone), morning(&longer));
    assert_eq!((longer.days, longer.days_apart), (80, 40));
    let told = |part: &Compared| (part.miss_less_by, part.range);
    assert_eq!(told(alone), told(longer), "equal days tell nothing");
}

#[test]
fn on_one_market_the_clock_that_ticks_as_it_does_is_nearer_than_one_too_quick_in_the_morning() {
    let mut other = market(1.0);
    let quick = |slot: usize| if slot < 25 { 0.001 } else { 0.0008 };
    let slots = (0..75).map(|slot| Some(quick(slot))).collect();
    other.past = other.market.past_of(slots);
    let (right, quick) = (true_market(), decays(&other));
    let found = compared(right, &quick, M, 200);
    let part = morning(&found);
    assert_eq!((part.days, part.days_apart), (10, 10));
    assert_eq!(part.against, Against::Nearer, "{part:?}");
    assert!(part.miss_less_by.unwrap() > 0.9, "{part:?}");
    let [of_right, of_quick] = part.years[0].off_by.map(Option::unwrap);
    assert!(of_right.abs() < 0.02 && of_quick > 0.1, "{part:?}");
    let turned = compared(&quick, right, M, 200);
    assert_eq!(morning(&turned).against, Against::Further);
    let report = clocks_json(right, &quick, 200);
    assert_eq!(report["rule"], "m");
    let rows = report["parts"].as_array().unwrap();
    assert_eq!(rows.len(), found.len());
    assert_eq!(rows[0]["part"], "09:30_to_11:20");
    assert_eq!(rows[0]["against_every_day_alike"], "nearer");
    assert_eq!(rows[0]["miss_less_by"], json!(part.miss_less_by));
    let year = &rows[0]["years"][0];
    let told = &year["real_less_predicted_over_time"];
    assert_eq!(
        (told, &year["days"]),
        (&json!([of_right, of_quick]), &json!(10))
    );
}
