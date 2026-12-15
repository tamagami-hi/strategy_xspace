use crate::archive::chain::columns::PriceField;
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg;
use crate::backtest::support::{session, sessions};
use crate::candles::built::PartialBar;
use crate::candles::frame::Cell;
use crate::candles::names::Timeframe;
use crate::candles::path::PathOrder;
use crate::candles::stock_matrix::Minutes;
use crate::candles::stock_source::{StockNeeds, StockSource};
use crate::candles::support::candle_fixtures;
use crate::clock::{Opens, unix_second};
use crate::exchange::Exchange;
use crate::registry::table::Registry;
use crate::view::View;
use crate::view::bars::Timeframe as BarTimeframe;
use crate::view::series::PriceSeries;
use std::num::NonZeroU16;
use std::sync::Arc;
use time::Time;
use time::macros::{date, time};

const DAY: time::Date = date!(2026 - 10 - 29);

const BOTH: StockNeeds = StockNeeds {
    equity: true,
    futures: true,
    options: false,
};

fn ms(clock: Time) -> u64 {
    unix_second(DAY, clock) * 1_000
}

fn mm(minutes: u32) -> StockSource {
    StockSource::new(
        candle_fixtures().join("SIDS"),
        "M&M",
        PathOrder::Adverse,
        BOTH,
    )
    .unwrap()
    .at(Timeframe::of_minutes(minutes).unwrap())
    .with_sessions(sessions().into())
}

fn ohlcv(minutes: &Minutes) -> Vec<(u64, [Option<i64>; 4], Option<u64>)> {
    minutes
        .iter()
        .map(|(start, cell): (&u64, &Cell)| {
            let prices = [cell.open(), cell.high(), cell.low(), cell.close()];
            (*start, prices, cell.volume())
        })
        .collect()
}

#[test]
fn a_stock_s_five_minute_bars_are_built_from_its_minutes_and_flagged_partial() {
    let (bars, built) = mm(5).bar_day(DAY).unwrap();
    let start = ms(time!(09:15));
    let bar = |open: i64, volume: u64| {
        let prices = [
            Some(open),
            Some(open + 350),
            Some(open - 100),
            Some(open + 240),
        ];
        vec![(start, prices, Some(volume))]
    };
    assert_eq!(ohlcv(bars.equity.as_ref().unwrap()), bar(320_000, 2_700));
    let held: Vec<_> = bars
        .futures
        .iter()
        .map(|(expiry, minutes)| (*expiry, ohlcv(minutes)))
        .collect();
    assert_eq!(
        held,
        [
            (date!(2026 - 11 - 24), bar(321_000, 900)),
            (date!(2027 - 02 - 23), bar(321_500, 900)),
        ]
    );
    let built = built.unwrap();
    assert_eq!(
        built.partial,
        [PartialBar {
            start_ms: start,
            missing_ms: vec![ms(time!(09:18)), ms(time!(09:19))],
        }]
    );
    assert_eq!(
        built.from.relative().display().to_string(),
        "1MIN/EQUITY/NSE/2026/2026-10-29.bin.zst"
    );
    assert!(built.minute_spots.is_empty());
}

#[test]
fn a_minute_at_or_after_the_close_is_in_no_bar_and_the_last_bar_is_short() {
    let source = mm(5).with_sessions(
        vec![session(
            31,
            Exchange::Nse,
            time!(09:17),
            date!(2024 - 10 - 01),
        )]
        .into(),
    );
    let (bars, built) = source.bar_day(DAY).unwrap();
    let equity = ohlcv(bars.equity.as_ref().unwrap());
    assert_eq!(
        equity,
        [(
            ms(time!(09:15)),
            [Some(320_000), Some(320_250), Some(319_900), Some(320_140)],
            Some(1_800)
        )]
    );
    assert!(built.unwrap().partial.is_empty());
    let grid = source.grid_on(DAY);
    assert!(grid.is_short(unix_second(DAY, time!(09:15))));
}

#[test]
fn a_one_minute_day_keeps_its_minutes_unbuilt() {
    let (bars, built) = mm(1).bar_day(DAY).unwrap();
    assert_eq!(bars, mm(1).minutes(DAY).unwrap());
    assert!(built.is_none());
}

#[test]
fn a_stock_s_five_minute_day_walks_each_bar_as_four_frames_a_quarter_apart() {
    let days = mm(5).open(DAY).unwrap();
    let matrix = &days.matrices()[0];
    let seen: Vec<(u64, Option<i64>)> = (0..matrix.len())
        .map(|frame| {
            let price = matrix.price(frame, 0, Leg::Spot, PriceField::Ltp);
            (matrix.second(frame), price)
        })
        .collect();
    let at = |clock| unix_second(DAY, clock);
    assert_eq!(
        seen,
        [
            (at(time!(09:16:15)), Some(320_000)),
            (at(time!(09:17:30)), Some(319_900)),
            (at(time!(09:18:45)), Some(320_350)),
            (at(time!(09:20:00)), Some(320_240)),
        ]
    );
    assert_eq!(days.walked().unwrap().grid.bar_seconds(), 300);
    assert_eq!(days.built().unwrap().partial.len(), 1);
}

#[test]
fn a_stock_s_five_minute_bar_sums_its_minute_volume_and_counts_its_missing_minutes() {
    let ids = Registry::default();
    let days = mm(5).with_traded(true).open(DAY).unwrap();
    let mut view = View::new(Arc::new(days), &ids);
    let five = BarTimeframe::Minutes(NonZeroU16::new(5).unwrap());
    let equity = PriceSeries::Matrix {
        kind: MatrixKind::Stocks,
        symbol: "M&M".into(),
        leg: Leg::Spot,
    };
    let track = view.track_bars(equity, five, time!(15:40), 0);
    view.advance(unix_second(DAY, time!(09:20)));
    let bars = view.bars(track).unwrap();
    let seen: Vec<_> = bars
        .iter()
        .map(|bar| {
            (
                bar.open, bar.high, bar.low, bar.close, bar.volume, bar.gapped,
            )
        })
        .collect();
    assert_eq!(
        seen,
        [(320_000, 320_350, 319_900, 320_240, Some(2_700), 120)]
    );
}
