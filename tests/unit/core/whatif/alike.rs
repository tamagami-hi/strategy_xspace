use super::*;
use crate::whatif::known::tests::known_on;
use crate::whatif::past::PastMinute;
use crate::whatif::played::tests::{DATE, Written, open_of};
use crate::whatif::spot::MINUTE;
use time::Date;
use time::macros::date;

const TEN: u16 = 10 * 60;
const MINUTES: [u16; 3] = [TEN - 60, TEN, TEN + 1];

fn day(date: Date, days_left: u16, vix_x100: [Option<i64>; 3]) -> Vec<PastMinute> {
    let of = |(minute, vix_x100)| PastMinute {
        date,
        minute,
        expiry: date,
        days_left,
        spot_paise: Some(1_400_000),
        vix_x100,
        smile: None,
        gap: None,
    };
    let whole = (MINUTES[0]..=MINUTES[2]).map(|minute| {
        let at = MINUTES.iter().position(|held| *held == minute);
        (minute, at.and_then(|at| vix_x100[at]))
    });
    whole.map(of).collect()
}

fn weekdays(count: usize) -> Vec<Date> {
    crate::whatif::made::weekdays(date!(2020 - 01 - 06), count)
}

fn trading(dates: &[Date]) -> TradingDays {
    let calendar = crate::whatif::days::tests::calendar(dates);
    TradingDays::held(&calendar, crate::exchange::Exchange::Nse, &[])
}

fn known(minute: u16) -> Known {
    let day = Written::candles(DATE).read();
    let since = u64::from(minute) - (9 * 60 + 15);
    known_on(&day, open_of(DATE) + since * MINUTE).unwrap()
}

#[test]
fn a_day_weighs_one_where_india_vix_was_the_same_and_less_the_further_off_it_was() {
    assert_eq!(weight(14.0, 14.0), 1.0);
    let near = |found: f64, expected: f64| assert!((found - expected).abs() < 1e-12);
    near(weight(14.0, 14.0 * 0.2_f64.exp()), (-0.5_f64).exp());
    near(weight(14.0, 14.0 / 0.4_f64.exp()), (-2.0_f64).exp());
}

#[test]
fn only_days_before_with_the_same_time_left_and_a_known_india_vix_are_alike() {
    let dates = weekdays(6);
    let mut rows = Vec::new();
    let now = known(TEN).india_vix().unwrap();
    let vix = [None, Some((now * 100.0).round() as i64), None];
    for (date, left) in dates.iter().zip([0, 1, 2, 1, 5, 1]) {
        rows.extend(day(*date, left, vix));
    }
    let unknown = [Some(1_400), None, Some(1_400)];
    rows.extend(day(date!(2020 - 02 - 03), 1, unknown));
    rows.extend(day(DATE, 1, vix));
    rows.extend(day(date!(2021 - 01 - 11), 1, vix));
    let table = PastTable::of(&rows);
    let held = known(TEN);
    let trading = trading(&dates);
    let alike: Vec<Alike<'_>> = days_alike(&held, &table, &trading).collect();
    let found: Vec<Date> = alike.iter().map(|held| held.day.date()).collect();
    assert_eq!(found, [dates[1], dates[3], dates[5]]);
    assert!(alike.iter().all(|held| held.weight == 1.0));
}

#[test]
fn before_half_past_nine_the_evenings_are_compared() {
    let dates = weekdays(4);
    let early = known(9 * 60 + 20);
    let evening = (early.india_vix().unwrap() * 100.0).round() as i64;
    let rows: Vec<PastMinute> = [dates[0], dates[1], dates[3]]
        .into_iter()
        .flat_map(|date| day(date, 1, [Some(3_000), Some(2_000), Some(evening)]))
        .collect();
    let table = PastTable::of(&rows);
    let trading = trading(&dates);
    let alike: Vec<Alike<'_>> = days_alike(&early, &table, &trading).collect();
    let found: Vec<(Date, f64)> = alike
        .iter()
        .map(|day| (day.day.date(), day.weight))
        .collect();
    assert_eq!(
        found,
        [(dates[1], 1.0)],
        "the day before the last is not held"
    );
}

#[test]
fn fewer_than_a_hundred_days_that_weigh_are_too_few() {
    let dates = weekdays(140);
    let held = known(TEN);
    let now = held.india_vix().unwrap() * 100.0;
    let table = |alike: usize| {
        let rows = dates.iter().enumerate().flat_map(|(at, date)| {
            let vix = if at < alike { now } else { now * 2.0 };
            day(*date, 1, [None, Some(vix.round() as i64), None])
        });
        PastTable::of(&rows.collect::<Vec<PastMinute>>())
    };
    let trading = trading(&dates);
    let enough = |alike| enough_past(&held, &table(alike), &trading);
    assert_eq!(enough(100), Ok(100));
    assert_eq!(enough(99), Err(NotKnown::FewPastDays(99)));
    assert_eq!(NotKnown::FewPastDays(99).name(), "few_past_days");
}
