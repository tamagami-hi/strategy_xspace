use super::*;
use crate::candles::frame::PRESENT;
use crate::candles::support::{ohlc, place};
use crate::exchange::Exchange;
use time::macros::{date, time};

const DAY: Date = date!(2023 - 03 - 06);

pub(crate) fn sessions() -> Vec<SessionRow> {
    let row = |exchange, segment, close, from| SessionRow {
        id: 1,
        exchange,
        segment,
        open: time!(9:15),
        close,
        expiring_index_close: None,
        effective_from: from,
        verified: true,
        on_date: None,
    };
    let late = |row: SessionRow| SessionRow {
        expiring_index_close: Some(time!(15:30)),
        ..row
    };
    Exchange::ALL
        .into_iter()
        .flat_map(|exchange| {
            let first = date!(2017 - 01 - 01);
            let (auction, after) = (date!(2026 - 08 - 03), date!(2026 - 12 - 07));
            [
                row(exchange, Segment::Fo, time!(15:30), first),
                row(exchange, Segment::Fo, time!(15:40), auction),
                late(row(exchange, Segment::Fo, time!(15:45), after)),
                row(exchange, Segment::Cm, time!(15:30), first),
                row(exchange, Segment::Cm, time!(15:15), auction),
                row(exchange, Segment::Cm, time!(15:30), after),
            ]
        })
        .collect()
}

fn frame(minute: u64, open: i64, close: i64) -> ChainFrame {
    let start = unix_second(DAY, time!(9:15)) + minute * MINUTE;
    let spot = Cell {
        flags: PRESENT,
        open,
        high: open.max(close),
        low: open.min(close),
        close,
        ..Cell::default()
    };
    ChainFrame {
        timestamp_ms: start * MILLIS,
        sequence: minute,
        spot,
        vix: Cell::default(),
        strikes: vec![2_500_000],
        calls: vec![Cell::default()],
        puts: vec![Cell::default()],
    }
}

#[test]
fn a_minute_s_close_is_known_when_the_minute_has_ended() {
    let open = unix_second(DAY, time!(9:15));
    let minutes = Minutes::of_chain(&[frame(0, 2_500_000, 2_501_000), frame(1, 2_501_000, 0)]);
    assert_eq!(minutes.opened(open), Some(25_000.0));
    assert_eq!(minutes.at(open), None);
    assert_eq!(minutes.at(open + MINUTE), Some(25_010.0));
    assert_eq!(minutes.at(open + 2 * MINUTE), None);
}

#[test]
fn the_closes_within_a_stretch_leave_out_its_start_and_hold_its_end() {
    let open = unix_second(DAY, time!(9:15));
    let frames: Vec<ChainFrame> = (0..5)
        .map(|minute| frame(minute, 2_500_000, 2_500_000 + minute as i64 * 100))
        .collect();
    let minutes = Minutes::of_chain(&frames);
    let held: Vec<f64> = minutes
        .within(open + MINUTE, open + 3 * MINUTE)
        .map(|(_, price)| price)
        .collect();
    assert_eq!(held, [25_001.0, 25_002.0]);
    assert_eq!(minutes.within(open + MINUTE, open + MINUTE).count(), 0);
}

#[test]
fn an_index_file_and_the_chain_of_its_day_give_the_same_minutes() {
    let read = |relative| place(relative);
    let index = crate::candles::read::read_candles(
        &ohlc(),
        &read("1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst"),
        crate::candles::read::Rows::All,
    )
    .unwrap();
    let minutes = Minutes::of_candles(&index);
    let first = unix_second(date!(2026 - 10 - 29), time!(9:16));
    let cell = index.reading.frames[0].cells[0];
    assert_eq!(
        minutes.at(first),
        cell.close().map(|paise| paise as f64 / 100.0)
    );
    assert!(minutes.at(first).is_some());
}

#[test]
fn the_index_s_own_hours_follow_its_segment_by_date() {
    let hours = |date| {
        let hours = Hours::of(&sessions(), Index::Nifty, date).unwrap();
        (hours.close - hours.open) / MINUTE
    };
    assert_eq!(hours(date!(2026 - 07 - 31)), 375);
    assert_eq!(hours(date!(2026 - 08 - 03)), 360);
    assert_eq!(hours(date!(2026 - 12 - 07)), 375);
    assert_eq!(Hours::of(&[], Index::Nifty, DAY), None);
}

#[test]
fn an_auction_ends_after_the_index_s_last_minute_or_there_is_none() {
    let hours = |date| Hours::of(&sessions(), Index::Nifty, date).unwrap();
    let ends = |date| hours(date).auction_ends(date);
    let first = date!(2026 - 08 - 03);
    assert_eq!(ends(first), Some(unix_second(first, time!(15:30))));
    assert_eq!(ends(date!(2026 - 07 - 31)), None);
    assert_eq!(ends(date!(2026 - 12 - 07)), None);
    let to_the_end = Hours {
        close: unix_second(first, time!(15:30)),
        ..hours(first)
    };
    assert_eq!(to_the_end.auction_ends(first), None);
}

#[test]
fn a_quarter_of_an_hour_without_a_new_level_is_a_standstill_flat_or_missing() {
    let hours = Hours::of(&sessions(), Index::Nifty, DAY).unwrap();
    let day = |held: &dyn Fn(u64) -> Option<f64>| {
        let closes = (1..=375).filter_map(|at| Some((hours.open + at * MINUTE, held(at)?)));
        hours.hold_a_standstill(&Minutes::of_closes(closes))
    };
    let level = |at: u64| 14_000.0 + at as f64;
    assert!(!day(&|at| Some(level(at))));
    let flat = |from: u64, to: u64| {
        move |at: u64| Some(level(if (from..to).contains(&at) { from } else { at }))
    };
    assert!(!day(&flat(100, 114)));
    assert!(day(&flat(100, 115)));
    assert!(day(&flat(360, 376)));
    let hole = |from: u64, to: u64| move |at: u64| (!(from..to).contains(&at)).then(|| level(at));
    assert!(!day(&hole(100, 113)));
    assert!(day(&hole(100, 114)));
    let twice = |at: u64| Some(level(if at == 130 { 100 } else { at }));
    assert!(!day(&twice), "a level met again is no standstill");
    assert!(!day(&hole(1, 14)));
    assert!(day(&hole(1, 15)));
    assert!(!day(&hole(362, 376)));
    assert!(day(&hole(361, 376)));
}

#[test]
fn what_lies_after_the_index_s_last_minute_is_no_standstill() {
    let first = date!(2026 - 08 - 03);
    let hours = Hours::of(&sessions(), Index::Nifty, first).unwrap();
    let closes = (1..=375).map(|at: u64| (hours.open + at * MINUTE, 24_000.0 + at.min(360) as f64));
    assert!(!hours.hold_a_standstill(&Minutes::of_closes(closes)));
}
