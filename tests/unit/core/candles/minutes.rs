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
    PathSource::new(root, nifty, PathOrder::Colour)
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
fn the_atm_straddle_weighs_each_minutes_close_by_the_smaller_leg_volume_from_its_first_minute() {
    let stamps = thursday().straddle_stamps(StraddleOf::Atm);
    assert_eq!(stamps.len(), 375);
    let even_minute = 8_000.0 + 8_000.0;
    let odd_minute = 8_100.0 + 7_980.0;
    assert_eq!(
        first_three(&stamps),
        [
            (at(time!(09:16:00)), Some(even_minute)),
            (at(time!(09:17:00)), Some((even_minute + odd_minute) / 2.0)),
            (
                at(time!(09:18:00)),
                Some((even_minute + odd_minute + even_minute) / 3.0)
            ),
        ]
    );
}

#[test]
fn a_fixed_strike_straddle_reads_that_strike_at_every_minute() {
    let stamps = thursday().straddle_stamps(StraddleOf::Strike(ABOVE));
    let even_minute = 6_400.0 + 12_400.0;
    let odd_minute = 6_420.0 + 12_300.0;
    assert_eq!(
        first_three(&stamps)[..2],
        [
            (at(time!(09:16:00)), Some(even_minute)),
            (at(time!(09:17:00)), Some((even_minute + odd_minute) / 2.0)),
        ]
    );
}

#[test]
fn one_option_weighs_its_close_by_its_own_volume() {
    let stamps = thursday().option_stamps(Side::Call, ATM);
    assert_eq!(
        first_three(&stamps)[..2],
        [
            (at(time!(09:16:00)), Some(8_000.0)),
            (at(time!(09:17:00)), Some(8_050.0)),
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
        time!(09:15:15),
        time!(09:15:30),
        time!(09:15:45),
        time!(09:16:00),
        time!(09:16:15),
        time!(09:16:30),
        time!(09:16:45),
        time!(09:17:00),
    ];
    let line = frames
        .iter()
        .map(|frame| view.straddle_vwap_by(StraddleOf::Atm, at(*frame)))
        .collect();
    (line, view.vwap_by(track, at(time!(09:17:00))))
}

#[test]
fn a_minutes_vwap_is_seen_from_its_closing_frame_and_the_three_before_see_the_last_minute() {
    let first = 16_000.0;
    let second = (16_000.0 + 16_080.0) / 2.0;
    let (line, option) = view_through(time!(09:17:00));
    assert_eq!(
        line,
        [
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
    let (early, unseen) = view_through(time!(09:16:45));
    assert_eq!(early[6], Some(first));
    assert_eq!((early[7], unseen), (None, None));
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
