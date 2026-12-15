use super::*;
use crate::archive::layout::Underlying;
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathSource;
use crate::candles::support::candle_fixtures;
use crate::clock::{Opens, unix_second};
use crate::registry::table::Registry;
use crate::view::View;
use crate::view::bars::Timeframe;
use crate::view::series::PriceSeries;
use std::num::NonZeroU16;
use std::sync::Arc;
use time::Time;
use time::macros::{date, time};

const THURSDAY: time::Date = date!(2026 - 07 - 30);
const ATM: i64 = 2_500_000;
const ABOVE: i64 = 2_505_000;

fn source(minutes: bool) -> PathSource {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let root = candle_fixtures().join("RUN");
    PathSource::new(root, nifty, PathOrder::Adverse)
        .unwrap()
        .with_minutes(minutes)
}

fn thursday() -> CandleMinutes {
    CandleMinutes::of(&source(true).read(THURSDAY).unwrap())
}

fn at(clock: Time) -> u64 {
    unix_second(THURSDAY, clock)
}

fn first_three(stamps: &[Stamp]) -> Vec<(u64, Option<f64>)> {
    stamps.iter().take(3).map(|s| (s.end, s.vwap)).collect()
}

#[test]
fn the_atm_straddle_weighs_each_minutes_close_by_the_smaller_leg_volume_after_its_first_minute() {
    let stamps = thursday().straddle_stamps(StraddleOf::Atm);
    assert_eq!(stamps.len(), 375);
    let even_minute = 8_000.0 + 8_000.0;
    let odd_minute = 8_100.0 + 7_980.0;
    assert_eq!(
        first_three(&stamps),
        [
            (at(time!(09:16:00)), None),
            (at(time!(09:17:00)), Some(odd_minute)),
            (at(time!(09:18:00)), Some((odd_minute + even_minute) / 2.0)),
        ]
    );
}

#[test]
fn a_fixed_strike_straddle_reads_that_strike_at_every_minute() {
    let stamps = thursday().straddle_stamps(StraddleOf::Strike(ABOVE));
    let even_minute = 6_400.0 + 12_400.0;
    let odd_minute = 6_420.0 + 12_300.0;
    assert_eq!(
        first_three(&stamps),
        [
            (at(time!(09:16:00)), None),
            (at(time!(09:17:00)), Some(odd_minute)),
            (at(time!(09:18:00)), Some((odd_minute + even_minute) / 2.0)),
        ]
    );
}

#[test]
fn one_option_weighs_its_close_by_its_own_volume() {
    let stamps = thursday().option_stamps(Side::Call, ATM);
    assert_eq!(
        first_three(&stamps),
        [
            (at(time!(09:16:00)), None),
            (at(time!(09:17:00)), Some(8_100.0)),
            (at(time!(09:18:00)), Some(8_050.0)),
        ]
    );
    assert!(
        thursday()
            .option_stamps(Side::Put, 1)
            .iter()
            .all(|stamp| stamp.vwap.is_none())
    );
}

#[test]
fn the_minutes_are_carried_only_when_asked_and_counted_in_the_days_bytes() {
    let without = source(false).open(THURSDAY).unwrap();
    assert!(without.candle_minutes().is_none());
    let with = source(true).open(THURSDAY).unwrap();
    let minutes = with.candle_minutes().unwrap();
    assert!(minutes.heap_bytes() > 0);
    assert_eq!(
        with.heap_bytes(),
        without.heap_bytes() + minutes.heap_bytes()
    );
}

fn view_through(clock: Time) -> (Vec<Option<f64>>, Option<f64>) {
    let ids = Registry::default();
    let days = Arc::new(source(true).open(THURSDAY).unwrap());
    let mut view = View::new(days, &ids);
    view.track_straddle_vwap(StraddleOf::Atm);
    let one = Timeframe::Minutes(NonZeroU16::MIN);
    let series = PriceSeries::Option {
        side: Side::Call,
        strike_paise: ATM,
    };
    let track = view.track_bars(series, one, time!(15:30:00), 0);
    view.advance(at(clock));
    let frames = [
        time!(09:16:00),
        time!(09:16:15),
        time!(09:16:30),
        time!(09:16:45),
        time!(09:17:00),
        time!(09:17:15),
        time!(09:17:30),
        time!(09:17:45),
        time!(09:18:00),
    ];
    let line = frames
        .iter()
        .map(|frame| view.straddle_vwap_by(StraddleOf::Atm, at(*frame)))
        .collect();
    (line, view.vwap_by(track, at(time!(09:18:00))))
}

#[test]
fn a_minutes_vwap_is_seen_from_its_closing_frame_and_the_three_before_see_the_last_minute() {
    let first = 16_080.0;
    let second = (16_080.0 + 16_000.0) / 2.0;
    let (line, option) = view_through(time!(09:18:00));
    assert_eq!(
        line,
        [
            None,
            None,
            None,
            None,
            Some(first),
            Some(first),
            Some(first),
            Some(first),
            Some(second)
        ]
    );
    assert_eq!(option, Some(8_050.0));
    let (early, unseen) = view_through(time!(09:17:45));
    assert_eq!(early[7], Some(first));
    assert_eq!((early[8], unseen), (None, None));
}

#[test]
fn without_the_minutes_a_candle_day_has_no_vwap_since_its_path_carries_no_volume() {
    let ids = Registry::default();
    let days = Arc::new(source(false).open(THURSDAY).unwrap());
    let mut view = View::new(days, &ids);
    view.track_straddle_vwap(StraddleOf::Atm);
    view.advance(at(time!(10:00:00)));
    assert_eq!(
        view.straddle_vwap_by(StraddleOf::Atm, at(time!(10:00:00))),
        None
    );
}

fn traded(close: i64, volume: Option<u64>) -> Option<Traded> {
    Some(Traded {
        close: Some(close),
        volume,
    })
}

fn listed_legs(side: Side, position: usize) -> Option<Traded> {
    match (side, position) {
        (Side::Call, 1) => traded(5_000, Some(7)),
        (Side::Put, 1) => traded(4_000, Some(3)),
        (Side::Call, 2) => traded(2_000, None),
        (Side::Put, 2) => traded(9_000, Some(5)),
        (Side::Put, 0) => traded(1_000, Some(4)),
        _ => None,
    }
}

#[test]
fn a_straddle_minute_sums_both_closes_at_its_strike_and_weighs_by_the_smaller_volume() {
    let strikes = [100, 200, 300];
    let bar = |spot, of| straddle_bar(60, &strikes, spot, of, listed_legs);
    let priced = |price, weight| Bar {
        end: 60,
        price,
        weight,
    };
    assert_eq!(bar(Some(190), StraddleOf::Atm), priced(Some(9_000), 3));
    assert_eq!(bar(None, StraddleOf::Atm), priced(None, 0));
    assert_eq!(bar(None, StraddleOf::Strike(300)), priced(Some(11_000), 0));
    assert_eq!(bar(Some(200), StraddleOf::Strike(100)), priced(None, 0));
    assert_eq!(bar(Some(200), StraddleOf::Strike(150)), priced(None, 0));
}
