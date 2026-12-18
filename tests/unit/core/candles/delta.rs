use super::*;
use crate::archive::layout::Underlying;
use crate::backtest::support::sessions;
use crate::candles::frame::DELTA;
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathSource;
use crate::candles::read::read_chain;
use crate::candles::support::{candle_fixtures, place};
use crate::clock::sources::SourceDays;
use crate::clock::unix_second;
use crate::tables::{RiskFreeRateRow, SessionRow};
use crate::view::View;
use std::sync::Arc;
use time::macros::{date, time};

const WEDNESDAY: &str = "1MIN/CHAIN/NSE/NIFTY/2026/2026-07-29.bin.zst";
const ENTERED: usize = 4;
const NEAR: usize = 6;
const GAP: usize = 7;
const SHORT: u64 = 40;
const RATE: RiskFreeRateRow = RiskFreeRateRow {
    id: 7,
    effective_from: date!(2026 - 01 - 01),
    rate_ppb: 55_000_000,
};

fn day() -> ChainDay {
    read_chain(&candle_fixtures().join("RUN"), &place(WEDNESDAY)).unwrap()
}

fn close_of(minute: usize) -> u64 {
    unix_second(date!(2026 - 07 - 29), time!(09:16)) + 60 * minute as u64
}

#[test]
fn fyers_delta_is_read_at_its_candle_s_close_and_never_before_the_second_reached() {
    let day = day();
    let delta = CandleDelta::of(&day, FrameGrid::MINUTE);
    let close = close_of(ENTERED);
    let frame = &day.reading.frames[ENTERED];
    let (strike, own) = (frame.strikes[GAP], frame.calls[GAP].delta());
    assert!(own.is_some());
    assert_eq!(
        SeenDelta::new(&delta, close).at(close, strike, Side::Call),
        own
    );
    assert_eq!(
        SeenDelta::new(&delta, close - 1).at(close, strike, Side::Call),
        None
    );
    let extreme = close - 15;
    assert_eq!(
        SeenDelta::new(&delta, close).at(extreme, strike, Side::Call),
        None
    );
    let put = frame.puts[GAP].delta();
    assert_eq!(
        SeenDelta::new(&delta, close).at(close, strike, Side::Put),
        put
    );
}

#[test]
fn a_short_last_bar_s_delta_is_keyed_by_its_close_on_the_walked_grid() {
    let day = day();
    let start = close_of(ENTERED) - 60;
    let grid = FrameGrid::MINUTE.closing_at(Some(start + SHORT));
    let delta = CandleDelta::of(&day, grid);
    let frame = &day.reading.frames[ENTERED];
    let seen = SeenDelta::new(&delta, start + 60);
    let own = frame.calls[GAP].delta();
    assert_eq!(seen.at(start + SHORT, frame.strikes[GAP], Side::Call), own);
    assert_eq!(seen.at(start + 60, frame.strikes[GAP], Side::Call), None);
}

fn walked(rows: &[SessionRow]) -> View<Arc<SourceDays>> {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let source = PathSource::new(candle_fixtures().join("RUN"), nifty, PathOrder::Adverse)
        .unwrap()
        .with_sessions(rows.into())
        .with_delta(true);
    let mut chain = day();
    for frame in &mut chain.reading.frames {
        frame.calls[GAP].flags &= !DELTA;
    }
    let mut view = View::new(Arc::new(source.walk(&chain)));
    view.advance(close_of(ENTERED));
    view
}

#[test]
fn close_deltas_take_fyers_own_and_compute_only_the_gaps_from_the_close() {
    let rows = sessions();
    let view = walked(&rows);
    let snapshot = view.at(close_of(ENTERED)).unwrap();
    let rates = [RATE];
    let pricing = Pricing {
        rates: &rates,
        sessions: &rows,
    };
    let deltas = CloseDeltas::new(snapshot, view.candle_delta(), pricing);
    let own = day().reading.frames[ENTERED].calls[NEAR].delta().unwrap();
    assert_eq!(deltas.delta(Side::Call, NEAR), Ok(own));
    assert_eq!(deltas.risk_free_rate(), None, "nothing computed yet");
    let basis = PriceBasis::Close;
    let priced = frame_pricing_by(&snapshot, &rates, &rows, basis).unwrap();
    let computed = priced.greeks(&snapshot, Side::Call, GAP).unwrap().delta;
    assert_eq!(deltas.delta(Side::Call, GAP), Ok(computed));
    assert_eq!(deltas.risk_free_rate(), Some(RATE.id));
    let unrated = Pricing {
        rates: &[],
        sessions: &rows,
    };
    let deltas = CloseDeltas::new(snapshot, view.candle_delta(), unrated);
    assert_eq!(deltas.delta(Side::Call, NEAR), Ok(own));
    assert_eq!(deltas.delta(Side::Call, GAP), Err(Unknown::NoRiskFreeRate));
}
