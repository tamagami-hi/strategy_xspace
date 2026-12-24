use crate::backtest::support::sessions;
use crate::exchange::Exchange;
use crate::margin::day::MarginDay;
use crate::margin::store::{Store, days, held, read_days, walked};
use crate::margin::support::{ATM, LOT, MONTHLY};
use crate::margin::walk::{Given, margin_days};
use crate::results::daily::{DataSource, DayStatus};
use crate::results::trades::Trade;
use crate::results::view::ViewDay;
use crate::span::support::{DAY, call, future};
use crate::span::table::Contract;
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

fn lost(day: &mut ViewDay, status: DayStatus) {
    day.kept = false;
    day.day.status = status;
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
    let across = walked(&store, &[carried()], &view);
    let dates: Vec<Date> = across.days.iter().map(|day| day.date).collect();
    assert_eq!((dates, across.lost), (vec![DAY, THIRD], 0));
}

#[test]
fn a_day_whose_market_data_is_lost_shows_no_margin_and_is_counted_while_held() {
    let store = store();
    for status in [DayStatus::NoData, DayStatus::AxisUntrusted] {
        let mut view = days(&[DAY, SECOND, THIRD]);
        lost(&mut view[1], status);
        let across = walked(&store, &[carried()], &view);
        let dates: Vec<Date> = across.days.iter().map(|day| day.date).collect();
        assert_eq!((dates, across.lost), (vec![DAY, THIRD], 1));
        assert!(across.days.iter().all(|day| day.m_t.is_some()));
        view[1].day.first_entry_ts = None;
        let beside = walked(&store, &[intraday(1, DAY)], &view);
        assert_eq!((beside.days.len(), beside.lost), (1, 0));
        view[1].day.first_entry_ts = Some(1);
        let entered = walked(&store, &[intraday(1, DAY)], &view);
        assert_eq!((entered.days.len(), entered.lost), (1, 1));
    }
}

#[test]
fn a_leg_whose_exit_had_no_price_is_margined_until_its_lost_day_and_no_longer() {
    let store = store();
    let unpriced = |id: u32, entered: Date| {
        let entry = (entered, time!(09:20), 30_000);
        held(id, call(MONTHLY, ATM), -LOT, entry, None)
    };
    let mut view = days(&[DAY, SECOND, THIRD]);
    view[1].kept = false;
    view[1].day = view[1].day.clone().lost();
    view[1].day.data_source = Some(DataSource::Candles);
    view[1].day.first_entry_ts = None;
    let alone = walked(&store, &[intraday(2, THIRD)], &view);
    let beside = walked(&store, &[unpriced(1, DAY), intraday(2, THIRD)], &view);
    let dates: Vec<Date> = beside.days.iter().map(|day| day.date).collect();
    assert_eq!((dates, beside.lost), (vec![DAY, THIRD], 1));
    assert_eq!(beside.days[1], alone.days[0]);
    assert_eq!(alone.lost, 1);
}

#[test]
fn a_long_option_is_carried_on_each_day_after_the_one_its_premium_was_paid() {
    let store = store();
    let dates = days(&[DAY, SECOND, THIRD]);
    let carried = |contract: Contract, quantity: i64| {
        let exit = Some((THIRD, time!(10:00), 30_000));
        let entry = (DAY, time!(09:20), 30_000);
        let trade = held(1, contract, quantity, entry, exit);
        read_days(&store, &[trade], &dates)
    };
    let flags = |read: &[MarginDay]| -> Vec<bool> {
        read.iter().map(|day| day.carries_long_option).collect()
    };
    let long = carried(call(MONTHLY, ATM), LOT);
    assert_eq!(flags(&long), [false, true, true]);
    let premiums: Vec<Option<i64>> = long.iter().map(|day| day.premium).collect();
    assert_eq!(premiums, [Some(65 * 30_000), Some(0), Some(0)]);
    assert_eq!(flags(&carried(call(MONTHLY, ATM), -LOT)), [false; 3]);
    assert_eq!(flags(&carried(future(MONTHLY), LOT)), [false; 3]);
}

#[test]
fn a_day_of_no_session_still_says_it_carries_a_long_option() {
    let given = Given {
        kind: crate::exchange::UnderlyingKind::Index,
        trades: &[held(
            1,
            call(MONTHLY, ATM),
            LOT,
            (DAY, time!(09:20), 30_000),
            None,
        )],
        days: &days(&[DAY, SECOND]),
        exchange: Exchange::Nse,
        sessions: &[],
        holidays: &[],
        folder: &store().folder(),
    };
    let walked = margin_days(&given, &mut |_, _| {}, &AtomicBool::new(false)).unwrap();
    let read = walked.days;
    let flags: Vec<bool> = read.iter().map(|day| day.carries_long_option).collect();
    assert_eq!(flags, [false, true]);
}

#[test]
fn the_walk_reports_each_held_day_as_it_is_read() {
    let store = store();
    let mut seen = Vec::new();
    let given = Given {
        kind: crate::exchange::UnderlyingKind::Index,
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
