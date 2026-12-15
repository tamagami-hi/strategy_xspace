use super::*;
use time::Weekday;
use time::macros::{date, datetime, time};

fn row(
    exchange: Exchange,
    segment: Segment,
    close: Time,
    expiring_index_close: Option<Time>,
    effective_from: Date,
) -> SessionRow {
    SessionRow {
        id: 0,
        exchange,
        segment,
        open: time!(09:15),
        close,
        expiring_index_close,
        effective_from,
        verified: false,
        on_date: None,
    }
}

fn seeded() -> Vec<SessionRow> {
    use Exchange::{Bse, Nse};
    use Segment::{Cm, Fo};
    vec![
        row(Nse, Fo, time!(15:30), None, date!(2024 - 10 - 01)),
        row(Nse, Fo, time!(15:40), None, date!(2026 - 08 - 03)),
        row(
            Nse,
            Fo,
            time!(15:45),
            Some(time!(15:30)),
            date!(2026 - 12 - 07),
        ),
        row(Bse, Fo, time!(15:30), None, date!(2024 - 10 - 01)),
        row(Bse, Fo, time!(15:40), None, date!(2026 - 08 - 03)),
        row(
            Bse,
            Fo,
            time!(15:45),
            Some(time!(15:30)),
            date!(2026 - 12 - 07),
        ),
        row(Nse, Cm, time!(15:30), None, date!(2024 - 10 - 01)),
        row(Nse, Cm, time!(15:15), None, date!(2026 - 08 - 03)),
        row(Nse, Cm, time!(15:30), None, date!(2026 - 12 - 07)),
    ]
}

fn holiday(date: Date, exchange: Exchange) -> HolidayRow {
    HolidayRow {
        date,
        exchange,
        kind: DayKind::Holiday,
    }
}

fn at(instant: OffsetDateTime) -> MarketHours {
    market_at(instant, &seeded(), &[])
}

fn open_until(closes: Time) -> MarketState {
    MarketState::Open { closes }
}

#[test]
fn the_dates_are_the_weekdays_the_cases_name() {
    assert_eq!(date!(2026 - 10 - 27).weekday(), Weekday::Tuesday);
    assert_eq!(date!(2026 - 07 - 31).weekday(), Weekday::Friday);
    assert_eq!(date!(2026 - 08 - 03).weekday(), Weekday::Monday);
    assert_eq!(date!(2026 - 12 - 04).weekday(), Weekday::Friday);
    assert_eq!(date!(2026 - 12 - 07).weekday(), Weekday::Monday);
    assert_eq!(date!(2026 - 10 - 31).weekday(), Weekday::Saturday);
    assert_eq!(date!(2026 - 11 - 01).weekday(), Weekday::Sunday);
    assert_eq!(date!(2026 - 11 - 10).weekday(), Weekday::Tuesday);
    assert_eq!(date!(2024 - 09 - 30).weekday(), Weekday::Monday);
}

#[test]
fn the_session_opens_at_its_open() {
    let before = at(datetime!(2026-10-27 09:14:59 +05:30));
    assert_eq!(before.state, MarketState::Closed);
    assert!(before.trading_day);
    assert!(!before.holds_work());
    let opened = at(datetime!(2026-10-27 09:15:00 +05:30));
    assert_eq!(opened.date, date!(2026 - 10 - 27));
    assert_eq!(opened.state, open_until(time!(15:40)));
    assert!(opened.holds_work());
}

#[test]
fn the_close_is_exclusive() {
    let last = at(datetime!(2026-10-27 15:39:59 +05:30));
    assert_eq!(last.state, open_until(time!(15:40)));
    let closed = at(datetime!(2026-10-27 15:40:00 +05:30));
    assert_eq!(closed.state, MarketState::Closed);
    assert!(!closed.holds_work());
}

#[test]
fn the_2026_08_03_rows_take_effect_on_their_date() {
    assert_eq!(
        at(datetime!(2026-07-31 15:35 +05:30)).state,
        MarketState::Closed
    );
    assert_eq!(
        at(datetime!(2026-07-31 15:29 +05:30)).state,
        open_until(time!(15:30))
    );
    assert_eq!(
        at(datetime!(2026-08-03 15:35 +05:30)).state,
        open_until(time!(15:40))
    );
}

#[test]
fn the_2026_12_07_rows_close_at_15_45_and_the_expiring_close_ends_nothing() {
    assert_eq!(
        at(datetime!(2026-12-04 15:42 +05:30)).state,
        MarketState::Closed
    );
    assert_eq!(
        at(datetime!(2026-12-07 15:42 +05:30)).state,
        open_until(time!(15:45))
    );
    assert_eq!(
        at(datetime!(2026-12-07 15:35 +05:30)).state,
        open_until(time!(15:45))
    );
}

#[test]
fn a_weekend_is_closed_and_no_trading_day() {
    for instant in [
        datetime!(2026-10-31 11:00 +05:30),
        datetime!(2026-11-01 11:00 +05:30),
    ] {
        let hours = at(instant);
        assert_eq!(hours.state, MarketState::Closed);
        assert!(!hours.trading_day);
        assert!(!hours.holds_work());
    }
    assert!(!is_trading_day(&[], Exchange::Nse, date!(2026 - 10 - 31)));
    let unknown = market_at(datetime!(2026-10-31 11:00 +05:30), &[], &[]);
    assert_eq!(unknown.state, MarketState::Closed);
}

#[test]
fn a_holiday_listed_for_both_exchanges_holds_nothing() {
    let listed = [
        holiday(date!(2026 - 11 - 10), Exchange::Nse),
        holiday(date!(2026 - 11 - 10), Exchange::Bse),
    ];
    let hours = market_at(datetime!(2026-11-10 11:00 +05:30), &seeded(), &listed);
    assert_eq!(hours.state, MarketState::Closed);
    assert!(!hours.trading_day);
    assert!(!hours.holds_work());
    let next = market_at(datetime!(2026-11-11 11:00 +05:30), &seeded(), &listed);
    assert_eq!(next.state, open_until(time!(15:40)));
}

#[test]
fn a_holiday_listed_for_one_exchange_alone_still_holds_the_other_s_session() {
    let nse_only = [holiday(date!(2026 - 11 - 10), Exchange::Nse)];
    assert!(!is_trading_day(
        &nse_only,
        Exchange::Nse,
        date!(2026 - 11 - 10)
    ));
    assert!(is_trading_day(
        &nse_only,
        Exchange::Bse,
        date!(2026 - 11 - 10)
    ));
    let hours = market_at(datetime!(2026-11-10 11:00 +05:30), &seeded(), &nse_only);
    assert_eq!(hours.state, open_until(time!(15:40)));
    assert!(hours.trading_day);
    assert!(hours.holds_work());
    let bse_only = [holiday(date!(2026 - 11 - 10), Exchange::Bse)];
    let hours = market_at(datetime!(2026-11-10 11:00 +05:30), &seeded(), &bse_only);
    assert_eq!(hours.state, open_until(time!(15:40)));
}

#[test]
fn the_latest_close_among_the_open_exchanges_is_reported() {
    let mut rows = seeded();
    rows.push(row(
        Exchange::Bse,
        Segment::Fo,
        time!(15:50),
        None,
        date!(2026 - 10 - 26),
    ));
    let hours = market_at(datetime!(2026-10-27 15:35 +05:30), &rows, &[]);
    assert_eq!(hours.state, open_until(time!(15:50)));
    let hours = market_at(datetime!(2026-10-27 15:45 +05:30), &rows, &[]);
    assert_eq!(hours.state, open_until(time!(15:50)));
    let nse_only: Vec<SessionRow> = seeded()
        .into_iter()
        .filter(|r| r.exchange == Exchange::Nse)
        .collect();
    let bse_off = [holiday(date!(2026 - 10 - 27), Exchange::Bse)];
    let hours = market_at(datetime!(2026-10-27 15:35 +05:30), &nse_only, &bse_off);
    assert_eq!(hours.state, open_until(time!(15:40)));
}

#[test]
fn a_session_with_no_row_in_force_is_unknown_and_held() {
    let before = at(datetime!(2024-09-30 11:00 +05:30));
    assert_eq!(before.state, MarketState::Unknown);
    assert!(before.trading_day);
    assert!(before.holds_work());
    let night = at(datetime!(2024-09-30 23:00 +05:30));
    assert_eq!(night.state, MarketState::Unknown);
    assert!(night.holds_work());
    let empty = market_at(datetime!(2026-10-27 20:00 +05:30), &[], &[]);
    assert_eq!(empty.state, MarketState::Unknown);
    assert!(empty.holds_work());
}

#[test]
fn one_exchange_unknown_holds_the_whole_day() {
    let nse_only: Vec<SessionRow> = seeded()
        .into_iter()
        .filter(|r| r.exchange == Exchange::Nse)
        .collect();
    let open = market_at(datetime!(2026-10-27 11:00 +05:30), &nse_only, &[]);
    assert_eq!(open.state, MarketState::Unknown);
    let after = market_at(datetime!(2026-10-27 18:00 +05:30), &nse_only, &[]);
    assert_eq!(after.state, MarketState::Unknown);
    assert!(after.holds_work());
}

#[test]
fn the_instant_is_read_in_ist() {
    let utc = market_at(datetime!(2026-10-27 03:45:00 UTC), &seeded(), &[]);
    assert_eq!(utc.date, date!(2026 - 10 - 27));
    assert_eq!(utc.state, open_until(time!(15:40)));
    let before = market_at(datetime!(2026-10-27 03:44:59 UTC), &seeded(), &[]);
    assert_eq!(before.state, MarketState::Closed);
    let late = market_at(datetime!(2026-10-30 19:00 UTC), &seeded(), &[]);
    assert_eq!(late.date, date!(2026 - 10 - 31));
    assert!(!late.trading_day);
}

fn listed(rows: &[(Date, Exchange)]) -> Vec<HolidayRow> {
    rows.iter()
        .map(|(date, exchange)| HolidayRow {
            date: *date,
            exchange: *exchange,
            kind: DayKind::Holiday,
        })
        .collect()
}

#[test]
fn a_year_s_sessions_are_counted_from_the_calendar_before_the_date_alone() {
    let holidays = listed(&[
        (date!(2025 - 02 - 26), Exchange::Nse),
        (date!(2025 - 02 - 26), Exchange::Bse),
        (date!(2026 - 10 - 20), Exchange::Nse),
        (date!(2026 - 10 - 21), Exchange::Bse),
    ]);
    let on = date!(2026 - 10 - 28);
    let weekdays = (1..=365)
        .map(|back| on - time::Duration::days(back))
        .filter(|day| !matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday))
        .count() as f64;
    assert_eq!(weekdays, 261.0);
    assert_eq!(sessions_before(on, Exchange::Nse, &holidays), Ok(260.0));
    assert_eq!(sessions_before(on, Exchange::Bse, &holidays), Ok(260.0));
    let monday_leaves = sessions_before(date!(2026 - 10 - 20), Exchange::Nse, &holidays);
    let holiday_enters = sessions_before(date!(2026 - 10 - 21), Exchange::Nse, &holidays);
    assert_eq!(holiday_enters, monday_leaves.map(|sessions| sessions - 1.0));
}

#[test]
fn a_window_reaching_a_year_without_holiday_rows_is_unknown_and_names_the_year() {
    let holidays = listed(&[
        (date!(2026 - 10 - 20), Exchange::Nse),
        (date!(2025 - 02 - 26), Exchange::Bse),
    ]);
    let missing = |exchange, first_year, last_year| {
        Err(Unannualised::HolidaysMissing {
            exchange,
            first_year,
            last_year,
        })
    };
    let on = date!(2026 - 10 - 28);
    assert_eq!(
        sessions_before(on, Exchange::Nse, &holidays),
        missing(Exchange::Nse, 2025, 2025)
    );
    assert_eq!(
        sessions_before(on, Exchange::Bse, &holidays),
        missing(Exchange::Bse, 2026, 2026)
    );
    assert_eq!(
        sessions_before(on, Exchange::Nse, &[]),
        missing(Exchange::Nse, 2025, 2026)
    );
    assert_eq!(
        sessions_before(date!(2026 - 01 - 01), Exchange::Nse, &holidays),
        missing(Exchange::Nse, 2025, 2025)
    );
    assert_eq!(
        sessions_before(date!(2027 - 01 - 01), Exchange::Nse, &holidays),
        Ok(260.0)
    );
}

#[test]
fn a_full_weekend_session_entered_counts_wherever_sessions_are_counted() {
    let budget = date!(2025 - 02 - 01);
    let full = HolidayRow {
        date: budget,
        exchange: Exchange::Nse,
        kind: DayKind::FullSession,
    };
    let listed = [
        holiday(date!(2024 - 12 - 25), Exchange::Nse),
        holiday(date!(2025 - 02 - 26), Exchange::Nse),
    ];
    let with = [listed.to_vec(), vec![full]].concat();
    assert!(is_trading_day(&with, Exchange::Nse, budget));
    assert!(!is_trading_day(&with, Exchange::Bse, budget));
    assert!(!is_trading_day(&listed, Exchange::Nse, budget));
    let hours = market_at(datetime!(2025-02-01 11:00 +05:30), &seeded(), &with);
    assert!(hours.trading_day);
    assert!(hours.holds_work());
    let (friday, monday) = (date!(2025 - 01 - 31), date!(2025 - 02 - 03));
    use crate::margin::sessions::sessions_to;
    assert_eq!(sessions_to(monday, friday, Exchange::Nse, &with), 2);
    assert_eq!(sessions_to(monday, friday, Exchange::Nse, &listed), 1);
    let later = date!(2025 - 06 - 02);
    let counted = |rows: &[HolidayRow]| sessions_before(later, Exchange::Nse, rows).unwrap();
    assert_eq!(counted(&with), counted(&listed) + 1.0);
}
