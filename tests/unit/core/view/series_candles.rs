use super::*;
use crate::archive::layout::Underlying;
use crate::backtest::support::sessions;
use crate::candles::built::built_bars;
use crate::candles::chain::ChainFrame;
use crate::candles::frame::Cell;
use crate::candles::names::Timeframe as CandleTimeframe;
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathSource;
use crate::candles::read::ChainDay;
use crate::candles::support::candle_fixtures;
use crate::clock::Opens;
use crate::registry::table::Registry;
use std::num::NonZeroU16;
use std::sync::Arc;
use time::macros::{date, time};

const DAY: Date = date!(2026 - 07 - 27);

fn every(minutes: u16) -> Timeframe {
    Timeframe::Minutes(NonZeroU16::new(minutes).unwrap())
}

fn source(minutes: u32) -> PathSource {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    PathSource::new(candle_fixtures().join("RUN_5M"), nifty, PathOrder::Adverse)
        .unwrap()
        .at(CandleTimeframe::of_minutes(minutes).unwrap())
        .with_sessions(sessions().into())
}

fn at(clock: Time) -> u64 {
    unix_second(DAY, clock)
}

fn candles(minutes: &ChainDay, by: u32, cell: impl Fn(&ChainFrame) -> Cell) -> Vec<(u64, Cell)> {
    let close = Some(at(time!(15:30)));
    let built = built_bars(minutes, CandleTimeframe::of_minutes(by).unwrap(), close);
    built
        .reading
        .frames
        .iter()
        .map(|frame| (frame.timestamp_ms / 1_000, cell(frame)))
        .filter(|(_, cell)| cell.exists())
        .collect()
}

fn read(bars: &[Bar]) -> Vec<(u64, i64, i64, i64, i64)> {
    bars.iter()
        .map(|bar| (bar.start, bar.open, bar.high, bar.low, bar.close))
        .collect()
}

fn expected(candles: &[(u64, Cell)]) -> Vec<(u64, i64, i64, i64, i64)> {
    candles
        .iter()
        .map(|(start, cell)| (*start, cell.open, cell.high, cell.low, cell.close))
        .collect()
}

#[test]
fn a_bar_on_candles_is_bar_8s_bar_of_the_runs_candles_seen_from_its_closing_frame() {
    let one = source(1);
    let ids = Registry::default();
    let mut view = View::new(Arc::new(one.open(DAY).unwrap()), &ids);
    let minutes = one.read(DAY).unwrap();
    let strike = minutes.reading.frames[0].strikes[5];
    let spot = view.track_bars(PriceSeries::ChainSpot, every(5), time!(15:30), 0);
    let call = PriceSeries::Option {
        side: crate::archive::chain::columns::Side::Call,
        strike_paise: strike,
    };
    let call = view.track_bars(call, every(5), time!(15:30), 0);
    view.advance(at(time!(15:30)));
    let bars = view.bars(spot).unwrap();
    assert_eq!(
        read(bars),
        expected(&candles(&minutes, 5, |frame| frame.spot))
    );
    assert_eq!(bars.len(), 75);
    for bar in bars {
        assert_eq!(bar.end, bar.start + 300);
        assert_eq!((bar.gapped, bar.partial, bar.volume), (0, false, None));
    }
    let calls = candles(&minutes, 5, |frame| frame.calls[5]);
    assert!(!calls.is_empty());
    assert_eq!(read(view.bars(call).unwrap()), expected(&calls));
    view.advance(at(time!(09:19:45)));
    assert_eq!(view.bars(spot).map(<[Bar]>::len), Some(0));
    view.advance(at(time!(09:20)));
    assert_eq!(view.bars(spot).map(<[Bar]>::len), Some(1));
}

#[test]
fn a_bar_missing_a_candle_counts_its_seconds_and_a_bar_cut_by_the_close_is_partial() {
    let one = source(1);
    let mut minutes = one.read(DAY).unwrap();
    minutes.reading.frames.remove(2);
    let ids = Registry::default();
    let mut view = View::new(Arc::new(one.walk(&minutes)), &ids);
    let five = view.track_bars(PriceSeries::ChainSpot, every(5), time!(15:30), 0);
    let sixty = view.track_bars(PriceSeries::ChainSpot, every(60), time!(15:30), 0);
    view.advance(at(time!(15:30)));
    let bars = view.bars(five).unwrap();
    assert_eq!(
        read(&bars[..1]),
        expected(&candles(&minutes, 5, |frame| frame.spot)[..1])
    );
    assert_eq!((bars[0].gapped, bars[1].gapped), (60, 0));
    let hours = view.bars(sixty).unwrap();
    assert_eq!(hours.len(), 7);
    let last = hours[6];
    assert_eq!((last.start, last.end), (at(time!(15:15)), at(time!(15:30))));
    assert!(last.partial && !hours[5].partial);
    assert_eq!(
        read(hours),
        expected(&candles(&minutes, 60, |frame| frame.spot))
    );
}

#[test]
fn a_five_minute_runs_fifteen_minute_bar_merges_three_of_its_bars() {
    let five = source(5);
    let ids = Registry::default();
    let mut view = View::new(Arc::new(five.open(date!(2026 - 07 - 24)).unwrap()), &ids);
    let fifteen = view.track_bars(PriceSeries::ChainSpot, every(15), time!(15:30), 0);
    view.advance(unix_second(date!(2026 - 07 - 24), time!(15:30)));
    let own = five.read(date!(2026 - 07 - 24)).unwrap();
    let bars = view.bars(fifteen).unwrap();
    assert_eq!(bars.len(), 25);
    for (k, bar) in bars.iter().enumerate() {
        let three = &own.reading.frames[3 * k..3 * k + 3];
        let spots: Vec<Cell> = three.iter().map(|frame| frame.spot).collect();
        assert_eq!(bar.start, three[0].timestamp_ms / 1_000);
        assert_eq!(bar.open, spots[0].open);
        assert_eq!(bar.high, spots.iter().map(|cell| cell.high).max().unwrap());
        assert_eq!(bar.low, spots.iter().map(|cell| cell.low).min().unwrap());
        assert_eq!(bar.close, spots[2].close);
    }
}

#[test]
fn an_option_bars_volume_on_candles_is_the_sum_of_its_candles_minute_volumes() {
    let one = source(1).with_minutes(true);
    let ids = Registry::default();
    let mut view = View::new(Arc::new(one.open(DAY).unwrap()), &ids);
    let minutes = one.read(DAY).unwrap();
    let strike = minutes.reading.frames[0].strikes[5];
    let call = PriceSeries::Option {
        side: crate::archive::chain::columns::Side::Call,
        strike_paise: strike,
    };
    let call = view.track_bars(call, every(5), time!(15:30), 0);
    let spot = view.track_bars(PriceSeries::ChainSpot, every(5), time!(15:30), 0);
    view.advance(at(time!(15:30)));
    let calls = candles(&minutes, 5, |frame| frame.calls[5]);
    let volumes: Vec<(u64, Option<u64>)> = view
        .bars(call)
        .unwrap()
        .iter()
        .map(|bar| (bar.start, bar.volume))
        .collect();
    let summed: Vec<(u64, Option<u64>)> = calls
        .iter()
        .map(|(start, cell)| (*start, cell.volume()))
        .collect();
    assert!(
        summed
            .iter()
            .any(|(_, volume)| volume.is_some_and(|v| v > 0))
    );
    assert_eq!(volumes, summed);
    assert!(
        view.bars(spot)
            .unwrap()
            .iter()
            .all(|bar| bar.volume.is_none())
    );
}
