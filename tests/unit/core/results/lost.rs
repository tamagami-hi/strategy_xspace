use super::LostDays;
use crate::results::daily::{DailyRow, DayStatus};
use crate::results::support::{day, trade};
use crate::results::trades::Trade;
use time::Date;
use time::macros::date;

const DAYS: [Date; 7] = [
    date!(2026 - 10 - 26),
    date!(2026 - 10 - 27),
    date!(2026 - 10 - 28),
    date!(2026 - 10 - 29),
    date!(2026 - 10 - 30),
    date!(2026 - 11 - 02),
    date!(2026 - 11 - 03),
];

fn row(place: usize, status: DayStatus) -> DailyRow {
    let row = DailyRow {
        date: DAYS[place],
        status,
        ..day()
    };
    match status {
        DayStatus::NoData => row.lost(),
        _ => row,
    }
}

fn entered(place: usize) -> Trade {
    Trade {
        entry_date: DAYS[place],
        ..trade(place as u32)
    }
}

fn of(statuses: [DayStatus; 7], entries: &[usize]) -> LostDays {
    let days: Vec<DailyRow> = statuses
        .into_iter()
        .enumerate()
        .map(|(place, status)| row(place, status))
        .collect();
    let trades: Vec<Trade> = entries.iter().map(|place| entered(*place)).collect();
    LostDays::of(days.iter(), &trades)
}

const T: DayStatus = DayStatus::Traded;
const L: DayStatus = DayStatus::NoData;
const N: DayStatus = DayStatus::NoTrade;

fn left(lost: &LostDays, entry: usize) -> Vec<bool> {
    let days = DAYS.iter();
    days.map(|date| lost.unpriced_left_by(DAYS[entry], *date))
        .collect()
}

#[test]
fn a_trade_with_no_exit_price_leaves_on_its_lost_day_and_the_next_cycle_holds_it_no_more() {
    let lost = of([T, L, T, T, L, T, T], &[0, 2, 5]);
    assert_eq!(lost.unpriced_closing(DAYS[0]), Some(DAYS[1]));
    assert_eq!(left(&lost, 0), [false, false, true, true, true, true, true]);
    assert_eq!(lost.unpriced_closing(DAYS[2]), Some(DAYS[4]));
}

#[test]
fn a_day_known_between_two_lost_ones_of_one_cycle_still_held_it() {
    let lost = of([T, L, L, T, L, T, T], &[0, 5]);
    assert_eq!(lost.unpriced_closing(DAYS[0]), Some(DAYS[4]));
    assert_eq!(
        left(&lost, 0),
        [false, false, false, false, false, true, true]
    );
}

#[test]
fn a_flat_day_after_the_lost_one_held_nothing() {
    let lost = of([T, L, N, N, T, T, T], &[0, 4]);
    assert_eq!(lost.unpriced_closing(DAYS[0]), Some(DAYS[1]));
    assert_eq!(left(&lost, 0), [false, false, true, true, true, true, true]);
}

#[test]
fn a_run_with_no_lost_day_leaves_nothing() {
    let lost = of([T, T, N, T, T, N, T], &[0, 3]);
    assert!(lost.is_empty());
    assert_eq!(left(&lost, 0), [false; 7]);
    assert_eq!(lost.unpriced_closing(DAYS[0]), None);
}
