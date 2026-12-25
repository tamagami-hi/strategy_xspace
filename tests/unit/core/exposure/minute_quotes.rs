use super::support::{ms, parts_sum, rates, row_on, view_day};
use crate::archive::layout::MatrixKind;
use crate::backtest::support::{session, sessions};
use crate::candles::support::candle_fixtures;
use crate::exchange::{Exchange, UnderlyingKind};
use crate::exposure::attribution::{Attributed, Attribution, Given, STEP_SECONDS};
use crate::exposure::day::Market;
use crate::exposure::holding::{Contract, Holding};
use crate::exposure::minute_quotes::quoted_of;
use crate::exposure::minutes::{MinuteBasis, Mixed, NO_MINUTE_FILE};
use crate::exposure::step::ViewPart;
use crate::exposure::stored::StoredView;
use crate::exposure::walk::walk;
use crate::results::daily::DataSource;
use crate::results::fills::Side;
use crate::results::support::trade;
use crate::results::trades::Trade;
use crate::tables::{Segment, SessionRow};
use std::sync::atomic::AtomicBool;
use time::macros::{date, time};
use time::{Date, Time};

const DAY: Date = date!(2026 - 10 - 29);
const MM_FUTURE: Date = date!(2026 - 11 - 24);
const ENTRY: Time = time!(09:16:00);
const EXIT: Time = time!(09:18:00);

fn quoted(symbol: &str, expiry: Option<Date>, side: Side, prices: (i64, i64)) -> Trade {
    Trade {
        underlying: symbol.to_string(),
        option_type: None,
        strike: None,
        expiry,
        entry_ts: ms(DAY, ENTRY),
        exit_ts: Some(ms(DAY, EXIT)),
        entry_date: DAY,
        side,
        quantity: 100,
        entry_price: prices.0,
        exit_price: Some(prices.1),
        ..trade(1)
    }
}

fn minute_view(trade: Trade, gross: i64) -> StoredView {
    let mut day = view_day(DAY, Some(gross));
    day.day.data_source = Some(DataSource::Candles);
    StoredView {
        underlying: trade.underlying.clone(),
        kind: UnderlyingKind::Stock,
        trades: vec![trade],
        days: vec![day],
        exchange: Exchange::Nse,
        iv: None,
        share_scales: Vec::new(),
    }
}

fn with_equity_session() -> Vec<SessionRow> {
    let mut rows = sessions();
    rows.push(SessionRow {
        segment: Segment::Cm,
        ..session(31, Exchange::Nse, time!(15:30), date!(2024 - 10 - 01))
    });
    rows
}

fn attribute(stored: &StoredView) -> Attributed {
    let empty = tempfile::tempdir().unwrap();
    let rates = rates();
    let sessions = with_equity_session();
    let minutes = MinuteBasis {
        folder: true,
        iv: None,
    };
    let mut part = Attribution::new(Given {
        view: "base",
        kind: stored.kind,
        trades: &stored.trades,
        days: &stored.days,
        market: Market {
            exchange: stored.exchange,
            rates: &rates,
            sessions: &sessions,
            step_seconds: STEP_SECONDS,
        },
        minutes,
    });
    let opened = part.dates();
    assert_eq!(opened, vec![DAY]);
    let source = Mixed {
        seconds: stored.sources(empty.path()),
        minutes: Some(stored.minute_days(&candle_fixtures().join("SIDS"), None)),
    };
    let stop = AtomicBool::new(false);
    walk(source, opened, &mut part, &mut |_, _| {}, &stop).unwrap();
    part.finish()
}

#[test]
fn a_future_leg_on_a_candle_day_reads_its_own_futures_file_all_delta() {
    let (entry_close, exit_close) = (321_040, 321_240);
    let (entry, exit) = (321_030, 321_250);
    let gross = -100 * (exit - entry);
    let stored = minute_view(
        quoted("M&M", Some(MM_FUTURE), Side::Sell, (entry, exit)),
        gross,
    );
    let attributed = attribute(&stored);
    let row = row_on(&attributed, DAY);
    assert_eq!(row.unknown, None, "{row:?}");
    assert_eq!(
        (row.gamma, row.theta, row.vega),
        (Some(0), Some(0), Some(0))
    );
    assert_eq!(row.delta, Some(-100 * (exit_close - entry_close)));
    assert_eq!(
        row.execution,
        Some(-100 * (entry_close - entry) - 100 * (exit - exit_close))
    );
    assert_eq!((row.residual, row.unread), (Some(0), Some(0)));
    assert_eq!(parts_sum(row), gross);
    assert_eq!(row.risk_free_rate_id, None);
    let book = attributed.book.first().unwrap();
    assert_eq!(book.delta, Some(-100.0));
    assert_eq!(book.forward_paise, Some(entry_close as f64));
}

#[test]
fn an_equity_leg_on_a_candle_day_reads_its_own_equity_file_all_delta() {
    let (entry_close, exit_close) = (150_040, 150_240);
    let (entry, exit) = (150_030, 150_250);
    let gross = 100 * (exit - entry);
    let stored = minute_view(quoted("INFY", None, Side::Buy, (entry, exit)), gross);
    let row = row_on(&attribute(&stored), DAY).clone();
    assert_eq!(row.unknown, None, "{row:?}");
    assert_eq!(
        (row.gamma, row.theta, row.vega),
        (Some(0), Some(0), Some(0))
    );
    assert_eq!(row.delta, Some(100 * (exit_close - entry_close)));
    assert_eq!(
        row.execution,
        Some(100 * (entry_close - entry) + 100 * (exit - exit_close))
    );
    assert_eq!((row.residual, row.unread), (Some(0), Some(0)));
    assert!(row.reads >= 2, "{row:?}");
}

#[test]
fn a_leg_whose_own_minute_file_does_not_hold_it_is_unknown_and_says_so() {
    let stored = minute_view(quoted("TCS", None, Side::Buy, (1_000, 1_100)), 10_000);
    let row = row_on(&attribute(&stored), DAY).clone();
    assert_eq!(row.unknown.as_deref(), Some(NO_MINUTE_FILE));
    assert_eq!(row.delta, None);
    let stored = minute_view(
        quoted("TCS", Some(MM_FUTURE), Side::Buy, (1_000, 1_100)),
        10_000,
    );
    let row = row_on(&attribute(&stored), DAY).clone();
    assert_eq!(row.unknown.as_deref(), Some(NO_MINUTE_FILE));
}

#[test]
fn a_leg_s_matrix_and_minute_file_follow_the_run_s_underlying_type_not_its_name() {
    let matrix = |symbol: &str, expiry, run| {
        let holding = Holding::of(&quoted(symbol, expiry, Side::Buy, (1, 2)), run).unwrap();
        let file = quoted_of(std::slice::from_ref(&holding))[0].kind;
        match holding.contract {
            Contract::Quoted { kind, .. } => (kind, file),
            Contract::Option { .. } => unreachable!(),
        }
    };
    let stocks = (MatrixKind::Stocks, MatrixKind::Stocks);
    let index = (MatrixKind::IndexFno, MatrixKind::IndexFno);
    assert_eq!(matrix("INFY", None, UnderlyingKind::Stock), stocks);
    assert_eq!(
        matrix("NIFTY", Some(MM_FUTURE), UnderlyingKind::Index),
        index
    );
    assert_eq!(
        matrix("NIFTYNXT50", Some(MM_FUTURE), UnderlyingKind::Index),
        index
    );
}
