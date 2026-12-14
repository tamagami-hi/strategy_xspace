use super::*;
use time::macros::{date, time};

const MUHURAT: Date = date!(2026 - 10 - 26);

fn regular(exchange: Exchange, close: Time, from: Date) -> SessionRow {
    SessionRow {
        id: 21,
        exchange,
        segment: Segment::Fo,
        open: time!(09:15),
        close,
        expiring_index_close: None,
        effective_from: from,
        verified: false,
        on_date: None,
    }
}

fn special(id: i64, exchange: Exchange, segment: Segment, date: Date) -> SessionRow {
    SessionRow {
        id,
        exchange,
        segment,
        open: time!(11:40),
        close: time!(13:00),
        expiring_index_close: None,
        effective_from: date,
        verified: false,
        on_date: Some(date),
    }
}

fn hours(rows: &[SessionRow], exchange: Exchange, date: Date) -> Option<(i64, Time, Time)> {
    session_in_force(rows, exchange, Segment::Fo, date).map(|row| (row.id, row.open, row.close))
}

#[test]
fn a_dated_row_is_in_force_on_its_own_date_and_on_no_other() {
    let rows = vec![
        regular(Exchange::Nse, time!(15:40), date!(2026 - 08 - 03)),
        special(7, Exchange::Nse, Segment::Fo, MUHURAT),
    ];
    let regular_day = Some((21, time!(09:15), time!(15:40)));
    assert_eq!(
        hours(&rows, Exchange::Nse, MUHURAT),
        Some((7, time!(11:40), time!(13:00)))
    );
    assert_eq!(
        hours(&rows, Exchange::Nse, date!(2026 - 10 - 25)),
        regular_day
    );
    assert_eq!(
        hours(&rows, Exchange::Nse, date!(2026 - 10 - 27)),
        regular_day
    );
    assert_eq!(
        hours(&rows, Exchange::Nse, date!(2027 - 03 - 01)),
        regular_day
    );
}

#[test]
fn a_dated_row_never_stands_for_another_exchange_or_segment() {
    let rows = vec![
        regular(Exchange::Nse, time!(15:40), date!(2026 - 08 - 03)),
        regular(Exchange::Bse, time!(15:40), date!(2026 - 08 - 03)),
        special(7, Exchange::Bse, Segment::Fo, MUHURAT),
        special(8, Exchange::Nse, Segment::Cm, MUHURAT),
    ];
    assert_eq!(
        hours(&rows, Exchange::Nse, MUHURAT).map(|found| found.0),
        Some(21)
    );
    assert_eq!(
        hours(&rows, Exchange::Bse, MUHURAT).map(|found| found.0),
        Some(7)
    );
    let cash = session_in_force(&rows, Exchange::Nse, Segment::Cm, MUHURAT);
    assert_eq!(cash.map(|row| row.id), Some(8));
}

#[test]
fn a_dated_row_is_in_force_where_no_regular_row_is() {
    let rows = vec![special(7, Exchange::Nse, Segment::Fo, MUHURAT)];
    assert_eq!(
        hours(&rows, Exchange::Nse, MUHURAT).map(|found| found.0),
        Some(7)
    );
    assert_eq!(hours(&rows, Exchange::Nse, date!(2026 - 10 - 27)), None);
}

#[test]
fn two_rows_in_force_from_one_date_are_neither_picked() {
    let rate = |id, from| RiskFreeRateRow {
        id,
        effective_from: from,
        rate_ppb: 50_000_000 + id,
    };
    let rows = [
        rate(1, date!(2026 - 06 - 06)),
        rate(2, date!(2026 - 10 - 01)),
        rate(3, date!(2026 - 10 - 01)),
    ];
    let found = |on| in_force(&rows, |_| true, |row| row.effective_from, on).map(|row| row.id);
    assert_eq!(found(date!(2026 - 09 - 30)), Some(1));
    assert_eq!(found(date!(2026 - 10 - 01)), None);
    assert_eq!(found(date!(2026 - 10 - 29)), None);
}
