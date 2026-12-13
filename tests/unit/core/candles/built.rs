use super::*;
use crate::candles::frame::{PRESENT, VOLUME};
use crate::candles::read::read_chain;
use crate::candles::support::{candle_fixtures, place};
use crate::clock::unix_second;
use time::macros::{date, time};
use time::{Date, Time};

const DAY: Date = date!(2026 - 07 - 27);
const MINUTE_CHAIN: &str = "1MIN/CHAIN/NSE/NIFTY/2026/2026-07-27.bin.zst";

fn minutes() -> ChainDay {
    read_chain(&candle_fixtures().join("RUN_5M"), &place(MINUTE_CHAIN)).unwrap()
}

fn every(count: u32) -> Timeframe {
    Timeframe::of_minutes(count).unwrap()
}

fn ms(clock: Time) -> u64 {
    unix_second(DAY, clock) * 1_000
}

fn close(clock: Time) -> Option<u64> {
    Some(unix_second(DAY, clock))
}

fn merged_by_hand(group: &[&Cell]) -> (i64, i64, i64, i64, u64) {
    let held: Vec<&&Cell> = group.iter().filter(|cell| cell.exists()).collect();
    (
        held[0].open,
        held.iter().map(|cell| cell.high).max().unwrap(),
        held.iter().map(|cell| cell.low).min().unwrap(),
        held[held.len() - 1].close,
        held.iter().map(|cell| cell.volume).sum(),
    )
}

fn prices(cell: &Cell) -> (i64, i64, i64, i64, u64) {
    (cell.open, cell.high, cell.low, cell.close, cell.volume)
}

#[test]
fn the_fixture_day_holds_every_minute_from_0915_to_1529() {
    let day = minutes();
    let frames = &day.reading.frames;
    assert_eq!(frames.len(), 375);
    assert_eq!(frames[0].timestamp_ms, ms(time!(09:15)));
    assert_eq!(frames[374].timestamp_ms, ms(time!(15:29)));
}

#[test]
fn a_five_minute_bar_takes_the_first_open_the_highest_high_the_lowest_low_the_last_close_and_the_summed_volume()
 {
    let day = minutes();
    let built = built_bars(&day, every(5), close(time!(15:30)));
    assert_eq!(built.place.timeframe, every(5));
    assert_eq!(built.place.date, DAY);
    let from = built.built.as_ref().unwrap();
    assert_eq!(from.from, day.place);
    assert!(from.partial.is_empty());
    let bars = &built.reading.frames;
    assert_eq!(bars.len(), 75);
    for (k, bar) in bars.iter().enumerate() {
        let group = &day.reading.frames[5 * k..5 * k + 5];
        assert_eq!(bar.timestamp_ms, group[0].timestamp_ms);
        assert_eq!(bar.strikes, group[0].strikes);
        let spots: Vec<&Cell> = group.iter().map(|frame| &frame.spot).collect();
        assert_eq!(prices(&bar.spot), merged_by_hand(&spots));
        assert_eq!(bar.spot.flags, PRESENT | VOLUME);
        for at in 0..bar.width() {
            let calls: Vec<&Cell> = group.iter().map(|frame| &frame.calls[at]).collect();
            if calls.iter().any(|cell| cell.exists()) {
                assert_eq!(prices(&bar.calls[at]), merged_by_hand(&calls));
                let last = calls.iter().rev().find(|cell| cell.exists()).unwrap();
                assert_eq!(bar.calls[at].oi(), last.oi());
                assert_eq!(bar.calls[at].iv(), last.iv());
            } else {
                assert!(!bar.calls[at].exists());
            }
        }
    }
    assert_eq!(built.reading.refused_frames(), day.reading.refused_frames());
}

#[test]
fn a_bar_missing_a_minute_is_built_from_the_rest_and_flagged_partial_with_that_minute() {
    let mut day = minutes();
    let gone = day.reading.frames.remove(2);
    assert_eq!(gone.timestamp_ms, ms(time!(09:17)));
    let built = built_bars(&day, every(5), close(time!(15:30)));
    let bars = &built.reading.frames;
    assert_eq!(bars.len(), 75);
    assert_eq!(bars[0].timestamp_ms, ms(time!(09:15)));
    assert_eq!(bars[0].spot.open, day.reading.frames[0].spot.open);
    assert_eq!(bars[0].spot.close, day.reading.frames[3].spot.close);
    let flagged = &built.built.as_ref().unwrap().partial;
    assert_eq!(
        flagged,
        &[PartialBar {
            start_ms: ms(time!(09:15)),
            missing_ms: vec![ms(time!(09:17))],
        }]
    );
}

#[test]
fn a_bar_with_every_minute_missing_is_no_bar() {
    let mut day = minutes();
    day.reading.frames.drain(0..5);
    let built = built_bars(&day, every(5), close(time!(15:30)));
    assert_eq!(built.reading.frames.len(), 74);
    assert_eq!(built.reading.frames[0].timestamp_ms, ms(time!(09:20)));
    assert!(built.built.unwrap().partial.is_empty());
}

#[test]
fn a_bar_whose_minute_has_no_volume_has_no_volume_but_keeps_its_prices() {
    let mut day = minutes();
    day.reading.frames[1].spot.flags = PRESENT;
    day.reading.frames[1].spot.volume = 0;
    let built = built_bars(&day, every(5), close(time!(15:30)));
    let first = &built.reading.frames[0].spot;
    assert_eq!(first.volume(), None);
    assert_eq!(first.open(), day.reading.frames[0].spot.open());
    assert!(built.reading.frames[1].spot.volume().is_some());
}

#[test]
fn the_last_sixty_minute_bar_is_short_and_holds_the_minutes_to_the_close() {
    let day = minutes();
    let built = built_bars(&day, every(60), close(time!(15:30)));
    let bars = &built.reading.frames;
    let starts: Vec<u64> = bars.iter().map(|bar| bar.timestamp_ms).collect();
    let expected: Vec<u64> = [
        time!(09:15),
        time!(10:15),
        time!(11:15),
        time!(12:15),
        time!(13:15),
        time!(14:15),
        time!(15:15),
    ]
    .into_iter()
    .map(ms)
    .collect();
    assert_eq!(starts, expected);
    assert_eq!(bars[6].spot.close, day.reading.frames[374].spot.close);
    assert_eq!(bars[6].spot.open, day.reading.frames[360].spot.open);
    assert!(built.built.unwrap().partial.is_empty());
}

#[test]
fn a_close_after_the_last_minute_flags_the_short_bars_missing_minutes() {
    let day = minutes();
    let built = built_bars(&day, every(60), close(time!(15:40)));
    let flagged = &built.built.as_ref().unwrap().partial;
    let missing: Vec<u64> = (30..40)
        .map(|minute| ms(Time::from_hms(15, minute, 0).unwrap()))
        .collect();
    assert_eq!(
        flagged,
        &[PartialBar {
            start_ms: ms(time!(15:15)),
            missing_ms: missing,
        }]
    );
}

#[test]
fn minutes_at_or_after_the_close_are_in_no_bar() {
    let day = minutes();
    let built = built_bars(&day, every(60), close(time!(15:00)));
    let bars = &built.reading.frames;
    assert_eq!(bars.len(), 6);
    assert_eq!(bars[5].timestamp_ms, ms(time!(14:15)));
    assert_eq!(bars[5].spot.close, day.reading.frames[344].spot.close);
}

#[test]
fn with_no_close_known_every_bar_is_whole() {
    let day = minutes();
    let built = built_bars(&day, every(60), None);
    let bars = &built.reading.frames;
    assert_eq!(bars.len(), 7);
    let flagged = &built.built.as_ref().unwrap().partial;
    assert_eq!(flagged.len(), 1);
    assert_eq!(flagged[0].start_ms, ms(time!(15:15)));
    assert_eq!(flagged[0].missing_ms.len(), 45);
}
