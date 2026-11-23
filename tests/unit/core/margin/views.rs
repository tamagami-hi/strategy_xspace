use crate::backtest::support::sessions;
use crate::exchange::Exchange;
use crate::margin::store::{Store, amounts, days, held, read_days};
use crate::margin::support::{ATM, LOT, MONTHLY};
use crate::margin::walk::{Given, margin_days};
use crate::results::daily::DayStatus;
use crate::results::trades::Trade;
use crate::results::view::ViewDay;
use crate::span::support::{DAY, call};
use std::sync::atomic::AtomicBool;
use time::Date;
use time::macros::{date, time};

const SECOND: Date = date!(2026 - 11 - 05);
const THIRD: Date = date!(2026 - 11 - 06);

fn store() -> Store {
    let store = Store::new();
    for day in [DAY, SECOND, THIRD] {
        store.whole_day(day);
    }
    store
}

fn intraday(id: u32, date: Date) -> Trade {
    let exit = Some((date, time!(10:00), 30_000));
    held(
        id,
        call(MONTHLY, ATM),
        -LOT,
        (date, time!(09:20), 30_000),
        exit,
    )
}

fn carried() -> Trade {
    let exit = Some((THIRD, time!(10:00), 30_000));
    held(
        1,
        call(MONTHLY, ATM),
        -LOT,
        (DAY, time!(09:20), 30_000),
        exit,
    )
}

fn removed(day: &mut ViewDay) {
    day.kept = false;
    day.removed_by = Some("dte".to_string());
}

fn gap(day: &mut ViewDay) {
    day.kept = false;
    day.day.status = DayStatus::NoData;
}

fn dates(store: &Store, trades: &[Trade], days: &[ViewDay]) -> Vec<Date> {
    let read = read_days(store, trades, days);
    read.iter().map(|day| day.date).collect()
}

#[test]
fn a_removed_day_has_no_row_and_a_kept_day_equals_the_base_view_s() {
    let store = store();
    let trades = [intraday(1, DAY), intraday(2, SECOND)];
    let base = read_days(&store, &trades, &days(&[DAY, SECOND]));
    let mut view = days(&[DAY, SECOND]);
    removed(&mut view[0]);
    let read = read_days(&store, &trades[1..], &view);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0], base[1]);
    assert!(read[0].m_t.is_some());
}

#[test]
fn a_position_carried_across_a_removed_day_is_margined_on_the_kept_ones() {
    let store = store();
    let mut view = days(&[DAY, SECOND, THIRD]);
    removed(&mut view[1]);
    assert_eq!(dates(&store, &[carried()], &view), [DAY, THIRD]);
}

#[test]
fn a_day_the_archive_could_not_open_still_blocks_the_margin_of_what_is_held() {
    let store = store();
    let mut view = days(&[DAY, SECOND, THIRD]);
    gap(&mut view[1]);
    let read = read_days(&store, &[carried()], &view);
    assert_eq!(read.len(), 3);
    assert_eq!(amounts(&read[1]), amounts(&read[2]));
    assert_eq!(read[1].m_t, Some(15_600_000 + 3_120_000));
    assert_eq!(dates(&store, &[intraday(1, DAY)], &view), [DAY]);
}

#[test]
fn the_walk_reports_each_held_day_as_it_is_read() {
    let store = store();
    let mut seen = Vec::new();
    let given = Given {
        trades: &[carried()],
        days: &days(&[DAY, SECOND, THIRD]),
        exchange: Exchange::Nse,
        sessions: &sessions(),
        holidays: &[],
        folder: &store.folder(),
    };
    let stop = AtomicBool::new(false);
    margin_days(&given, &mut |done, of| seen.push((done, of)), &stop).unwrap();
    assert_eq!(seen, [(1, 3), (2, 3), (3, 3)]);
}

#[test]
fn the_same_view_reads_the_same_days_from_the_tables_it_kept() {
    let store = store();
    let trades = [carried()];
    let first = read_days(&store, &trades, &days(&[DAY, SECOND, THIRD]));
    let second = read_days(&store, &trades, &days(&[DAY, SECOND, THIRD]));
    assert_eq!(first, second);
}
