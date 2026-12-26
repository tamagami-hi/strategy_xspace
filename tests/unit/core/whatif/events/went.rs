use super::*;
use crate::whatif::made::weekdays;
use crate::whatif::past::PastMinute;
use crate::whatif::past_table::PastTable;
use time::Date;
use time::macros::date;

pub(crate) const OPENS: u16 = 9 * 60 + 15;

pub(crate) type Made = (Date, Vec<Option<f64>>, fn(usize) -> f64);

pub(crate) fn table(days: &[Made]) -> PastTable {
    let rows = days.iter().flat_map(|(date, levels, vix)| {
        let of = |(at, level): (usize, &Option<f64>)| PastMinute {
            date: *date,
            minute: OPENS + at as u16,
            expiry: *date,
            days_left: 0,
            spot_paise: level.map(|level| (level * 100.0).round() as i64),
            vix_x100: Some((vix(at) * 100.0).round() as i64),
            smile: None,
            gap: None,
        };
        levels.iter().enumerate().map(of)
    });
    PastTable::of(&rows.collect::<Vec<PastMinute>>())
}

pub(crate) fn days(table: &PastTable) -> Vec<DayBefore<'_>> {
    let held = table.days_before(Date::MAX);
    held.map(|then| DayBefore {
        then,
        closes: then.minutes().end - 1,
        evening: then.day_before(),
    })
    .collect()
}

fn near(found: Option<f64>, expected: f64) {
    let found = found.unwrap_or(f64::NAN);
    assert!((found - expected).abs() < 1e-4, "{found} for {expected}");
}

fn two(levels: Vec<Option<f64>>) -> PastTable {
    let evening = vec![Some(98.0), Some(97.0), Some(96.0), None];
    table(&[
        (date!(2022 - 01 - 03), evening, |_| 8.0),
        (date!(2022 - 01 - 04), levels, |at| 10.0 + at as f64),
    ])
}

fn levels() -> Vec<Option<f64>> {
    let mut levels = vec![Some(100.0); 21];
    for (at, level) in [(1, 101.0), (2, 102.01), (3, 98.98), (4, 99.99), (18, 105.0)] {
        levels[at] = Some(level);
    }
    levels
}

#[test]
fn the_index_went_as_far_as_its_furthest_minute_either_way() {
    let held = two(levels());
    let day = days(&held)[1];
    near(day.went(OPENS + 1, OPENS + 2), 1.0);
    near(day.went(OPENS + 1, OPENS + 4), 2.0);
    near(day.went(OPENS, OPENS + 2), 2.01);
    near(day.went(OPENS + 5, OPENS + 17), 0.0);
    assert_eq!(day.went(OPENS + 2, OPENS + 2), None);
    assert_eq!(day.went(OPENS - 1, OPENS + 2), None);
    assert_eq!(day.went(OPENS + 2, OPENS + 21), None);
    let shorter = DayBefore {
        closes: OPENS + 10,
        ..day
    };
    assert_eq!(shorter.went(OPENS + 5, OPENS + 11), None);
}

#[test]
fn a_missing_minute_gives_no_figure_to_the_stretch_it_lies_in() {
    let mut gone = levels();
    gone[3] = None;
    let held = two(gone);
    let day = days(&held)[1];
    assert_eq!(day.went(OPENS + 1, OPENS + 4), None);
    assert_eq!(day.went(OPENS + 3, OPENS + 5), None);
    near(day.went(OPENS + 1, OPENS + 2), 1.0);
}

#[test]
fn india_vix_is_the_evening_s_in_the_first_quarter_hour_and_then_its_own_minute_s() {
    let held = two(levels());
    let day = days(&held)[1];
    let span = |seen_at: u16| Span {
        seen_at,
        from: OPENS + 17,
        to: OPENS + 18,
    };
    near(day.by_vix(span(0)), 5.0 / 8.0);
    near(day.by_vix(span(OPENS + 14)), 5.0 / 8.0);
    near(day.by_vix(span(OPENS + 15)), 5.0 / 25.0);
    let alone = DayBefore {
        evening: None,
        ..day
    };
    assert_eq!(alone.by_vix(span(OPENS + 14)), None);
    near(alone.by_vix(span(OPENS + 17)), 5.0 / 27.0);
}

#[test]
fn a_night_and_the_day_s_way_are_counted_from_the_evening_s_last_price() {
    let held = two(levels());
    let day = days(&held)[1];
    let night = day.night().unwrap();
    assert_eq!((night.kind, night.vix), (NightKind::Ordinary, 8.0));
    near(Some(night.percent), 100.0 * 4.0 / 96.0);
    near(day.since_the_evening(), 100.0 * 9.0 / 96.0);
    let first = days(&held)[0];
    assert!(first.night().is_none() && first.since_the_evening().is_none());
}

#[test]
fn an_event_at_another_minute_is_held_against_what_is_usual_at_each_of_the_two() {
    let day = |calm: f64, lively: f64| {
        let mut levels = vec![Some(100.0); 41];
        levels[21] = Some(100.0 + calm);
        levels[31] = Some(100.0 + lively);
        levels
    };
    let dates = weekdays(date!(2022 - 01 - 03), 102);
    let made = |count: usize| -> Vec<Made> {
        let ordinary = dates[..count].iter();
        let ordinary = ordinary.map(|date| -> Made { (*date, day(1.0, 4.0), |_| 10.0) });
        let last: Made = (dates[count], day(3.0, 8.0), |_| 10.0);
        ordinary.chain([last]).collect()
    };
    let at = |minute: u16| Span {
        seen_at: OPENS + minute,
        from: OPENS + minute,
        to: OPENS + minute + 5,
    };
    let (now, then) = (at(20), at(30));
    assert_eq!(now.moved(OPENS + 20, OPENS + 30), Some(then));
    assert_eq!(now.moved(OPENS + 21, 0), None);
    let held = table(&made(100));
    let (wild, ordinary) = days(&held)
        .split_last()
        .map(|(a, b)| (*a, b.to_vec()))
        .unwrap();
    let mut usual = Usual::of(ordinary);
    near(usual.at(now), 0.1);
    near(usual.at(then), 0.4);
    near(usual.times(&wild, (now, now), 0.1), 3.0);
    near(usual.times(&wild, (then, now), 0.1), 2.0);
    let few = table(&made(99));
    let (wild, ordinary) = days(&few)
        .split_last()
        .map(|(a, b)| (*a, b.to_vec()))
        .unwrap();
    let mut usual = Usual::of(ordinary);
    assert_eq!(usual.times(&wild, (then, now), 0.1), None);
    near(usual.times(&wild, (now, now), 0.1), 3.0);
}

#[test]
fn the_middle_path_is_read_as_a_day_is_and_a_halted_one_until_its_halt() {
    const NONE: f32 = f32::NAN;
    let spot = [
        [100.0, 100.0, 100.0, NONE],
        [101.0, 98.0, 100.0, NONE],
        [NONE, 100.0, 103.0, NONE],
    ];
    let paths = Paths::of(30, 4, [spot.concat(), vec![0.01; 12], vec![1.0; 12]]);
    near(drawn(&paths, 0, 2), 2.0);
    near(drawn(&paths, 0, 1), 1.0);
    near(drawn(&paths, 1, 2), 100.0 * 2.0 / 98.0);
    assert_eq!(drawn(&paths, 2, 2), None);
}

#[test]
fn the_middle_of_an_even_count_lies_between_its_two() {
    assert_eq!(middle(vec![4.0, 1.0, 3.0]), Some(3.0));
    assert_eq!(middle(vec![4.0, 1.0, 3.0, 2.0]), Some(2.5));
    assert_eq!(middle(Vec::new()), None);
}
