use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::archive::support::{named, one_frame_day};
use crate::backtest::support::sessions;
use crate::candles::iv::{IvForm, atm_iv};
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathSource;
use crate::candles::read::ChainDay;
use crate::candles::support::candle_fixtures;
use crate::clock::sources::SourceDays;
use crate::exposure::support::{Quote, frame as chain_frame};
use crate::market_table::minutes::Pricing;
use crate::view::View;
use std::sync::Arc;
use time::macros::{date, time};

const DAY: Date = date!(2026 - 10 - 29);
const EXPIRY: Date = date!(2026 - 11 - 24);
const FORWARD: f64 = 1_512.0;
const RATE: f64 = 0.0525;
const SIGMA: f64 = 0.27;

fn rates() -> Vec<RiskFreeRateRow> {
    vec![RiskFreeRateRow {
        id: 3,
        effective_from: date!(2026 - 06 - 06),
        rate_ppb: 52_500_000,
    }]
}

fn indices_expiring_early() -> Vec<SessionRow> {
    let early = |row| SessionRow {
        expiring_index_close: Some(time!(15:30)),
        ..row
    };
    sessions().into_iter().map(early).collect()
}

fn source_of(symbol: &str) -> PathSource {
    let underlying = Underlying::of_tradingsymbol(symbol).unwrap();
    PathSource::of_stock(
        candle_fixtures().join("SIDS"),
        underlying,
        PathOrder::Adverse,
    )
    .unwrap()
}

fn years_from(second: u64) -> f64 {
    let left = unix_second(EXPIRY, time!(15:40)) - second;
    left as f64 / (365.0 * 86_400.0)
}

fn priced_at_sigma(day: ChainDay) -> ChainDay {
    let mut day = day;
    for frame in &mut day.reading.frames {
        let years = years_from(frame.timestamp_ms / 1000 + 60);
        for (side, cells) in [(Side::Call, &mut frame.calls), (Side::Put, &mut frame.puts)] {
            for (cell, strike) in cells.iter_mut().zip(&frame.strikes) {
                let strike = *strike as f64 / PAISE;
                let priced = black76(side, FORWARD, strike, years, RATE, SIGMA).unwrap();
                let close = (priced.price * PAISE).round() as i64;
                cell.close = close;
                cell.high = cell.high.max(close);
                cell.low = cell.low.min(close);
            }
        }
    }
    day
}

fn seen(source: &PathSource, day: &ChainDay, second: u64) -> View<Arc<SourceDays>> {
    let mut view = View::new(Arc::new(source.walk(day)));
    view.advance(second);
    view
}

#[test]
fn a_stock_s_options_give_back_the_iv_their_closes_were_priced_at() {
    let (rates, sessions) = (rates(), sessions());
    let source = source_of("INFY");
    let day = priced_at_sigma(source.read(DAY).unwrap());
    let second = unix_second(DAY, time!(09:16));
    let view = seen(&source, &day, second);
    let chain = view.latest().unwrap();
    let priced = frame_pricing_by(&chain, &rates, &sessions, PriceBasis::Close).unwrap();
    assert!((priced.forward_paise - FORWARD * PAISE).abs() < 2.0);
    let discount = (-RATE * years_from(second)).exp();
    for position in 0..chain.strikes().len() {
        let call = priced.greeks(&chain, Side::Call, position).unwrap();
        let put = priced.greeks(&chain, Side::Put, position).unwrap();
        assert!((call.iv - SIGMA).abs() < 1e-4, "{call:?}");
        assert!((put.iv - SIGMA).abs() < 1e-4, "{put:?}");
        assert!((call.delta - put.delta - discount).abs() < 1e-4);
    }
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    for form in [IvForm::Black76, IvForm::Black76Frames] {
        let atm = atm_iv(&chain, form, None, pricing).unwrap();
        assert!((atm - SIGMA).abs() < 1e-4, "{atm}");
    }
}

#[test]
fn a_stock_option_s_time_runs_to_its_own_close_not_to_an_expiring_index_s() {
    let (rates, sessions) = (rates(), indices_expiring_early());
    let second = unix_second(DAY, time!(09:16));
    for symbol in ["INFY", "M&M"] {
        let source = source_of(symbol);
        let view = seen(&source, &source.read(DAY).unwrap(), second);
        let chain = view.latest().unwrap();
        let priced = frame_pricing_by(&chain, &rates, &sessions, PriceBasis::Close).unwrap();
        assert_eq!(priced.years, years_from(second), "{symbol}");
        assert_eq!((priced.rate, priced.risk_free_rate_id), (RATE, 3));
    }
}

#[test]
fn an_index_with_no_exchange_row_stays_unclassified_and_is_never_taken_for_a_stock() {
    let quote = Quote {
        strike: 2_500_000,
        call: [1_000, 990, 1_010],
        put: [1_000, 990, 1_010],
    };
    let frame = chain_frame(unix_second(DAY, time!(09:16)) as i64 * 1000, &[quote]);
    let root = one_frame_day("NIFTYNXT50", "2026-10-29", "2026-11-24", &frame);
    let day = DayColumns::open(root.path(), named("NIFTYNXT50"), DAY, &WIRE_ORDER);
    let mut view = View::new(Arc::new(day.unwrap()));
    view.advance(unix_second(DAY, time!(09:16)));
    let priced = frame_pricing(&view.latest().unwrap(), &rates(), &sessions());
    assert_eq!(priced, Err(Unknown::Unclassified));
}
