use super::*;
use time::macros::{date, datetime, time};

const MUHURAT: Date = date!(2026 - 11 - 08);

fn regular(exchange: Exchange) -> SessionRow {
    SessionRow {
        id: 1,
        exchange,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:40),
        expiring_index_close: None,
        effective_from: date!(2026 - 08 - 03),
        verified: false,
        on_date: None,
    }
}

fn muhurat(exchange: Exchange, date: Date) -> SessionRow {
    SessionRow {
        id: 2,
        open: time!(18:00),
        close: time!(19:15),
        effective_from: date,
        on_date: Some(date),
        ..regular(exchange)
    }
}

fn rows(specials: &[(Exchange, Date)]) -> Vec<SessionRow> {
    let mut rows = vec![regular(Exchange::Nse), regular(Exchange::Bse)];
    rows.extend(
        specials
            .iter()
            .map(|(exchange, date)| muhurat(*exchange, *date)),
    );
    rows
}

#[test]
fn a_special_session_on_a_sunday_holds_work_during_its_own_hours() {
    assert_eq!(MUHURAT.weekday(), Weekday::Sunday);
    let both = rows(&[(Exchange::Nse, MUHURAT), (Exchange::Bse, MUHURAT)]);
    let during = market_at(datetime!(2026-11-08 18:30 +05:30), &both, &[]);
    assert_eq!(
        during.state,
        MarketState::Open {
            closes: time!(19:15)
        }
    );
    assert!(during.trading_day && during.holds_work());
    let before = market_at(datetime!(2026-11-08 17:59:59 +05:30), &both, &[]);
    assert_eq!(
        (before.state, before.trading_day),
        (MarketState::Closed, true)
    );
    let after = market_at(datetime!(2026-11-08 19:15 +05:30), &both, &[]);
    assert_eq!(after.state, MarketState::Closed);
    let next_sunday = market_at(datetime!(2026-11-15 18:30 +05:30), &both, &[]);
    assert_eq!(
        (next_sunday.state, next_sunday.trading_day),
        (MarketState::Closed, false)
    );
}

#[test]
fn a_special_session_on_a_holiday_opens_its_exchange_alone() {
    let diwali = date!(2026 - 11 - 10);
    let listed = [
        HolidayRow {
            date: diwali,
            exchange: Exchange::Nse,
            kind: DayKind::Holiday,
        },
        HolidayRow {
            date: diwali,
            exchange: Exchange::Bse,
            kind: DayKind::Holiday,
        },
    ];
    let nse = rows(&[(Exchange::Nse, diwali)]);
    let evening = market_at(datetime!(2026-11-10 18:30 +05:30), &nse, &listed);
    assert_eq!(
        evening.state,
        MarketState::Open {
            closes: time!(19:15)
        }
    );
    let morning = market_at(datetime!(2026-11-10 10:00 +05:30), &nse, &listed);
    assert_eq!(morning.state, MarketState::Closed);
}
