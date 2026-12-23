use super::*;
use crate::candles::built::built_bars;
use crate::candles::read::read_chain;
use crate::candles::support::{ohlc, place};
use crate::exchange::Exchange;
use crate::feed::candle_files::CandleFiles;
use crate::instrument::InstrumentKey;
use crate::tables::{Segment, SessionRow};
use time::macros::{date, time};

const CHAIN: &str = "1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst";
const OVERLAP: Date = date!(2026 - 10 - 29);
const WIDE: Date = date!(2024 - 03 - 28);

fn files() -> CandleFiles {
    CandleFiles { root: ohlc() }
}

fn key(text: &str) -> InstrumentKey {
    InstrumentKey::parse(text).unwrap()
}

fn session(exchange: Exchange) -> SessionRow {
    SessionRow {
        id: 0,
        exchange,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2024 - 01 - 01),
        verified: false,
        on_date: None,
    }
}

fn sessions() -> Vec<SessionRow> {
    vec![session(Exchange::Nse), session(Exchange::Bse)]
}

fn rows(keys: &[InstrumentKey], date: Date, frame: &str) -> Vec<CandleRow> {
    let frame = FileFrame::parse(frame).unwrap();
    files()
        .rows(keys, date, frame, &sessions(), &mut Years::default())
        .unwrap()
        .rows
}

#[test]
fn five_and_sixty_minute_bars_equal_the_engines_built_bars() {
    let minutes = read_chain(&ohlc(), &place(CHAIN)).unwrap();
    let strike = minutes.reading.frames[0].strikes[2];
    let option = key(&format!(
        "OPT:NFO:NIFTY:{}:{strike}:PE",
        minutes.header.expiry_date
    ));
    for (frame, size) in [("5m", 5), ("60m", 60)] {
        let timeframe = Timeframe::of_minutes(size).unwrap();
        let built = built_bars(&minutes, timeframe, None);
        let ours = rows(&[option], OVERLAP, frame);
        let theirs: Vec<(u64, Cell)> = built
            .reading
            .frames
            .iter()
            .map(|bar| (bar.timestamp_ms, bar.puts[2]))
            .filter(|(_, cell)| cell.exists())
            .collect();
        assert_eq!(ours.len(), theirs.len(), "{frame}");
        for (row, (start, cell)) in ours.iter().zip(&theirs) {
            assert_eq!(row.ts_open_ms, *start, "{frame}");
            assert_eq!(
                (row.open, row.high, row.low, row.close),
                (cell.open, cell.high, cell.low, cell.close),
                "{frame}"
            );
            assert_eq!(row.volume, cell.volume(), "{frame}");
            assert_eq!(row.oi, cell.oi(), "{frame}");
            assert_eq!(row.greeks[1], cell.delta(), "{frame}");
        }
    }
}

#[test]
fn a_missing_minute_shows_in_gapped_and_changes_no_other_bar() {
    let spot = key("IDX:NSE:NIFTY");
    let five = rows(&[spot], OVERLAP, "5m");
    assert_eq!(five.len(), 3);
    assert_eq!(five[0].gapped, Some(0));
    assert_eq!(five[1].gapped, Some(60));
    assert_eq!(five[2].gapped, Some(240));
    let minutes = rows(&[spot], OVERLAP, "1m");
    let first: Vec<&CandleRow> = minutes.iter().take(5).collect();
    assert_eq!(five[0].open, first[0].open);
    assert_eq!(five[0].close, first[4].close);
    assert_eq!(
        five[0].high,
        first.iter().map(|row| row.high).max().unwrap()
    );
    assert_eq!(five[0].ts_close_ms, five[0].ts_open_ms + 300_000);
}

#[test]
fn a_volume_with_one_unknown_minute_is_absent() {
    let tcs = key("EQ:NSE:TCS");
    let five = rows(&[tcs], WIDE, "5m");
    let with_twenty = five
        .iter()
        .find(|row| {
            row.ts_open_ms == crate::feed::candle_pages::day_start_ms(WIDE) + (9 * 60 + 35) * 60_000
        })
        .unwrap();
    assert_eq!(with_twenty.volume, None);
    assert!(five.iter().filter(|row| row.volume.is_some()).count() >= 4);
    let mm = rows(&[key("EQ:NSE:M&M")], WIDE, "5m");
    assert!(mm.iter().any(|row| row.gapped == Some(60)));
}

#[test]
fn the_last_hour_of_an_fo_day_is_short_and_says_so_and_an_indexs_is_not_marked() {
    let future = key("FUT:BFO:SENSEX:2024-04-26");
    let index = key("IDX:BSE:SENSEX");
    let hours = rows(&[future, index], WIDE, "60m");
    let close = crate::clock::unix_second(WIDE, time!(15:30)) * 1000;
    let last_future = hours.iter().rfind(|row| row.instrument == 0).unwrap();
    assert_eq!(last_future.partial, Some(true));
    assert_eq!(last_future.ts_close_ms, close);
    let futures: Vec<&CandleRow> = hours.iter().filter(|row| row.instrument == 0).collect();
    assert!(
        futures[..futures.len() - 1]
            .iter()
            .all(|row| row.partial == Some(false))
    );
    let last_index = hours.iter().rfind(|row| row.instrument == 1).unwrap();
    assert_eq!(last_index.partial, None);
    assert_eq!(last_index.ts_close_ms, last_index.ts_open_ms + 3_600_000);
    let minutes: usize = rows(&[future], WIDE, "1m").len();
    let counted: u64 = futures
        .iter()
        .map(|row| {
            (row.ts_close_ms - row.ts_open_ms) / 60_000 - u64::from(row.gapped.unwrap()) / 60
        })
        .sum();
    assert_eq!(counted, minutes as u64, "no minute is dropped");
}

#[test]
fn a_day_candle_runs_midnight_to_midnight_built_from_the_minutes() {
    let spot = key("IDX:BSE:SENSEX");
    let day = rows(&[spot], WIDE, "1d");
    assert_eq!(day.len(), 1);
    let start = crate::feed::candle_pages::day_start_ms(WIDE);
    assert_eq!(day[0].ts_open_ms, start);
    assert_eq!(day[0].ts_close_ms, start + 86_400_000);
    assert_eq!(day[0].built, Some(true));
    assert_eq!((day[0].gapped, day[0].partial), (None, None));
    let minutes = rows(&[spot], WIDE, "1m");
    assert_eq!(day[0].open, minutes[0].open);
    assert_eq!(day[0].close, minutes.last().unwrap().close);
}

#[test]
fn every_timeframe_name_is_known_and_nothing_else() {
    for name in ["1m", "3m", "5m", "10m", "15m", "30m", "60m", "1d"] {
        assert!(FileFrame::parse(name).is_ok(), "{name}");
    }
    assert_eq!(FileFrame::parse("2m").unwrap_err().code(), "bad_timeframe");
}
