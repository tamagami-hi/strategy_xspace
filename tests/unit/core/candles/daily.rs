use super::{DailySpots, Earlier};
use crate::candles::support::{candle_fixtures, copied, repriced};
use crate::clock::unix_second;
use crate::exchange::Exchange;
use crate::expr::Bar;
use crate::tables::{DayKind, HolidayRow};
use std::sync::atomic::AtomicBool;
use time::Date;
use time::macros::{date, time};

const MONDAY: Date = date!(2026 - 07 - 27);
const WEDNESDAY: Date = date!(2026 - 07 - 29);
const FRIDAY: Date = date!(2026 - 07 - 31);

fn read(dates: &[Date], lookback: usize, holidays: &[HolidayRow]) -> DailySpots {
    let root = candle_fixtures().join("RUN");
    let go = AtomicBool::new(false);
    let named = ("NIFTY", Exchange::Nse);
    DailySpots::read(&root, named, (dates, lookback), holidays, &go).unwrap()
}

fn ranges(earlier: &Earlier) -> Vec<(i64, i64, i64)> {
    earlier
        .bars
        .iter()
        .map(|bar| (bar.high, bar.low, bar.close))
        .collect()
}

const QUIET: (i64, i64, i64) = (2_500_150, 2_499_950, 2_500_000);
const FELL: (i64, i64, i64) = (2_505_150, 2_474_950, 2_475_000);

#[test]
fn the_sessions_before_a_day_come_oldest_first_and_stop_at_the_lookback() {
    let daily = read(&[WEDNESDAY, FRIDAY], 3, &[]);
    assert_eq!(ranges(&daily.before(FRIDAY)), [QUIET, FELL, QUIET]);
    assert_eq!(daily.before(FRIDAY).missing, None);
    let two = read(&[FRIDAY], 2, &[]);
    assert_eq!(ranges(&two.before(FRIDAY)), [FELL, QUIET]);
}

#[test]
fn a_bar_ends_at_its_last_minutes_close() {
    let daily = read(&[FRIDAY], 1, &[]);
    let [Bar { end, volume, .. }] = daily.before(FRIDAY).bars[..] else {
        panic!("one session was asked");
    };
    let thursday_half_past_three = 1_785_405_600;
    assert_eq!((end, volume), (thursday_half_past_three, None));
}

#[test]
fn a_session_with_no_file_ends_the_walk_there_and_is_named() {
    let earlier = read(&[WEDNESDAY], 4, &[]).before(WEDNESDAY);
    assert_eq!(ranges(&earlier), [QUIET, QUIET]);
    let missing = earlier.missing.unwrap();
    assert_eq!(missing.date, date!(2026 - 07 - 24));
    assert!(
        missing
            .why
            .starts_with("no 1-minute spot candle file for NIFTY"),
        "{}",
        missing.why
    );
}

#[test]
fn a_holiday_is_stepped_over_and_a_full_weekend_session_is_not() {
    let row = |date, kind| HolidayRow {
        date,
        exchange: Exchange::Nse,
        kind,
    };
    let holiday = read(&[FRIDAY], 2, &[row(WEDNESDAY, DayKind::Holiday)]);
    assert_eq!(ranges(&holiday.before(FRIDAY)), [QUIET, QUIET]);
    let saturday = date!(2026 - 07 - 25);
    let full = read(&[MONDAY], 1, &[row(saturday, DayKind::FullSession)]);
    assert_eq!(full.before(MONDAY).missing.unwrap().date, saturday);
}

#[test]
fn a_day_with_candles_that_the_calendar_does_not_count_is_named() {
    let row = HolidayRow {
        date: WEDNESDAY,
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    };
    let label = read(&[FRIDAY], 2, &[row]).label().unwrap();
    assert!(
        label.contains("the candles also hold 2026-07-29, which"),
        "{label}"
    );
    assert_eq!(read(&[FRIDAY], 2, &[]).label(), None);
}

#[test]
fn a_stopped_read_answers_nothing() {
    let root = candle_fixtures().join("RUN");
    let stop = AtomicBool::new(true);
    let named = ("NIFTY", Exchange::Nse);
    assert_eq!(
        DailySpots::read(&root, named, (&[FRIDAY], 2), &[], &stop),
        None
    );
}

#[test]
fn a_view_at_a_shorter_lookback_equals_a_read_at_it() {
    let row = HolidayRow {
        date: WEDNESDAY,
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    };
    for holidays in [Vec::new(), vec![row]] {
        let wide = read(&[FRIDAY], 5, &holidays);
        let narrow = read(&[FRIDAY], 2, &holidays);
        let view = wide.view(2);
        assert_eq!(view.lookback(), 2);
        assert_eq!(view.before(FRIDAY), narrow.before(FRIDAY));
        assert_eq!(view.label(), narrow.label());
    }
    let late = read(&[FRIDAY], 1, &[row_on(date!(2026 - 07 - 28))]);
    let wider = read(&[FRIDAY], 4, &[row_on(date!(2026 - 07 - 28))]);
    assert_eq!(wider.view(1).label(), late.label());
    assert_ne!(wider.label(), late.label());
}

fn row_on(date: Date) -> HolidayRow {
    HolidayRow {
        date,
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    }
}

#[test]
fn a_session_with_a_price_of_0_has_no_bar_and_is_named() {
    let root = copied(&candle_fixtures().join("RUN"));
    let file = root
        .path()
        .join("1MIN/INDEX/NSE/NIFTY/2026/2026-07-29.bin.zst");
    let ten = (unix_second(WEDNESDAY, time!(10:00)) * 1_000, (0, 2));
    repriced(&file, ten.0, ten.1, 0);
    let go = AtomicBool::new(false);
    let named = ("NIFTY", Exchange::Nse);
    let daily = DailySpots::read(root.path(), named, (&[FRIDAY], 3), &[], &go).unwrap();
    let earlier = daily.before(FRIDAY);
    assert_eq!(ranges(&earlier), [QUIET]);
    let missing = earlier.missing.unwrap();
    assert_eq!(missing.date, WEDNESDAY);
    assert_eq!(
        missing.why,
        "a 1-minute spot candle of NIFTY has a price of 0"
    );
}
