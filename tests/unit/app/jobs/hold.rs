use super::*;
use time::macros::{date, datetime, time};

fn session(id: i64, exchange: Exchange, close: Time, from: Date) -> SessionRow {
    SessionRow {
        id,
        exchange,
        segment: Segment::Fo,
        open: time!(09:15),
        close,
        expiring_index_close: None,
        effective_from: from,
        verified: false,
    }
}

fn both() -> Vec<SessionRow> {
    vec![
        session(1, Exchange::Nse, time!(15:40), date!(2026 - 08 - 03)),
        session(2, Exchange::Bse, time!(15:40), date!(2026 - 08 - 03)),
    ]
}

fn holiday(exchange: Exchange) -> HolidayRow {
    HolidayRow {
        date: date!(2026 - 10 - 30),
        exchange,
    }
}

#[test]
fn inside_the_session_work_is_held_until_the_close_in_force() {
    let hold = hold_at(datetime!(2026-10-30 10:00 +05:30), &both(), &[]);
    assert!(hold.holds_work());
    assert!(hold.hours.trading_day);
    assert_eq!(hold.held_until, Some(datetime!(2026-10-30 15:40 +05:30)));
    assert_eq!(hold.opens, Some(datetime!(2026-10-30 09:15 +05:30)));
    assert_eq!(hold.closes, Some(datetime!(2026-10-30 15:40 +05:30)));
    assert_eq!(
        hold.closed_after_session(datetime!(2026-10-30 10:00 +05:30)),
        None
    );
}

#[test]
fn at_the_close_the_hold_ends_and_the_day_counts_as_closed_after_its_session() {
    let close = datetime!(2026-10-30 15:40 +05:30);
    let hold = hold_at(close, &both(), &[]);
    assert!(!hold.holds_work());
    assert_eq!(hold.held_until, None);
    assert_eq!(
        hold.closed_after_session(close),
        Some(date!(2026 - 10 - 30))
    );
    let morning = datetime!(2026-10-30 09:14:59 +05:30);
    let before = hold_at(morning, &both(), &[]);
    assert!(!before.holds_work());
    assert_eq!(before.closed_after_session(morning), None);
}

#[test]
fn a_weekend_has_no_session_and_no_close() {
    let saturday = datetime!(2026-10-31 11:00 +05:30);
    let hold = hold_at(saturday, &both(), &[]);
    assert!(!hold.holds_work());
    assert!(!hold.hours.trading_day);
    assert_eq!((hold.opens, hold.closes), (None, None));
    assert_eq!(hold.closed_after_session(saturday), None);
}

#[test]
fn a_holiday_on_one_exchange_still_holds_and_on_both_releases() {
    let at = datetime!(2026-10-30 10:00 +05:30);
    let one = hold_at(at, &both(), &[holiday(Exchange::Nse)]);
    assert!(one.holds_work());
    let all = hold_at(
        at,
        &both(),
        &[holiday(Exchange::Nse), holiday(Exchange::Bse)],
    );
    assert!(!all.holds_work());
    assert!(!all.hours.trading_day);
    assert_eq!(all.closes, None);
}

#[test]
fn a_trading_day_without_an_fo_row_holds_all_day_with_no_known_end() {
    let only_nse = vec![session(
        1,
        Exchange::Nse,
        time!(15:40),
        date!(2026 - 08 - 03),
    )];
    let evening = datetime!(2026-10-30 20:00 +05:30);
    let hold = hold_at(evening, &only_nse, &[]);
    assert!(hold.holds_work());
    assert_eq!(hold.held_until, None);
    assert_eq!(hold.closed_after_session(evening), None);
}

#[test]
fn a_later_close_on_one_exchange_is_the_days_close() {
    let rows = vec![
        session(1, Exchange::Nse, time!(15:30), date!(2026 - 08 - 03)),
        session(2, Exchange::Bse, time!(15:45), date!(2026 - 08 - 03)),
    ];
    let hold = hold_at(datetime!(2026-10-30 15:35 +05:30), &rows, &[]);
    assert!(hold.holds_work());
    assert_eq!(hold.held_until, Some(datetime!(2026-10-30 15:45 +05:30)));
    assert_eq!(hold.closes, Some(datetime!(2026-10-30 15:45 +05:30)));
}
