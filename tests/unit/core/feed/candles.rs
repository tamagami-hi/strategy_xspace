use super::*;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::archive::support::fixtures;
use crate::exchange::Exchange;
use crate::registry::log::read_log;
use std::cell::Cell;
use std::fs;
use std::sync::Arc;
use time::macros::{date, time};

fn feed() -> Feed {
    let log = fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap();
    Feed {
        archive: fixtures().join("archive"),
        store: None,
        registry: Arc::new(read_log(&log).registry),
    }
}

fn session() -> SessionRow {
    SessionRow {
        id: 0,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2026 - 01 - 01),
        verified: false,
        on_date: None,
    }
}

fn spot(feed: &Feed) -> Vec<(Instrument, Origin)> {
    let instrument = Instrument::resolve(&feed.registry, "1").unwrap();
    let origin = Origin::of(&instrument.key, None).unwrap();
    vec![(instrument, origin)]
}

fn query(frame: &str, from_ms: u64, to_ms: u64) -> CandleQuery {
    CandleQuery {
        frame: CandleFrame::parse(frame).unwrap(),
        from_ms,
        to_ms,
        allow_untrusted: false,
    }
}

const OPEN_MS: u64 = 1_793_245_500_000;

#[test]
fn a_closed_bar_is_built_from_the_seconds_and_a_forming_one_is_not_answered() {
    let feed = feed();
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let day = DayColumns::open(&feed.archive, nifty, date!(2026 - 10 - 29), &[]).unwrap();
    let held = |second: u64| second > OPEN_MS / 1000 && second <= OPEN_MS / 1000 + 60;
    let spots: Vec<i64> = (0..day.len())
        .filter(|frame| held(day.second(*frame)))
        .filter_map(|frame| day.spot(frame))
        .collect();
    assert_eq!(spots.len() + 1, day.len());
    let asked = query("1m", OPEN_MS - 1000, OPEN_MS + 60_000);
    let candles = feed.candles(&spot(&feed), asked, &[session()]).unwrap();
    assert_eq!(candles.rows.len(), 1);
    let bar = candles.rows[0].bar;
    assert_eq!(bar.start, OPEN_MS / 1000);
    assert_eq!(bar.end, OPEN_MS / 1000 + 60);
    assert_eq!(bar.open, spots[0]);
    assert_ne!(Some(bar.open), day.spot(0));
    assert_eq!(bar.close, *spots.last().unwrap());
    assert_eq!(bar.high, *spots.iter().max().unwrap());
    assert_eq!(bar.low, *spots.iter().min().unwrap());
    assert_eq!(bar.volume, None);
    assert!(bar.gapped > 0);
    let forming = query("1m", OPEN_MS - 1000, OPEN_MS + 59_000);
    let candles = feed.candles(&spot(&feed), forming, &[session()]).unwrap();
    assert!(candles.rows.is_empty());
}

#[test]
fn a_bar_closed_at_or_before_from_is_left_out() {
    let feed = feed();
    let asked = query("1m", OPEN_MS + 60_000, OPEN_MS + 120_000);
    let candles = feed.candles(&spot(&feed), asked, &[session()]).unwrap();
    assert!(candles.rows.is_empty());
}

#[test]
fn each_timeframe_has_its_span_and_nothing_else_is_a_timeframe() {
    let feed = feed();
    let far = OPEN_MS + 40 * DAY_MS;
    assert_eq!(
        feed.candles(&spot(&feed), query("1m", OPEN_MS, far), &[session()])
            .unwrap_err()
            .code(),
        "span_too_large"
    );
    assert!(
        feed.candles(&spot(&feed), query("5m", OPEN_MS, far), &[session()])
            .is_ok()
    );
    assert_eq!(
        CandleFrame::parse("2m").unwrap_err().code(),
        "bad_timeframe"
    );
    assert_eq!(
        CandleFrame::parse("1d").unwrap().timeframe,
        Timeframe::Session
    );
    assert_eq!(CandleFrame::parse("60m").unwrap().span_days, 365);
}

#[test]
fn no_session_in_force_is_refused_and_nothing_is_guessed() {
    let feed = feed();
    let asked = query("1m", OPEN_MS - 1000, OPEN_MS + 60_000);
    assert_eq!(
        feed.candles(&spot(&feed), asked, &[]).unwrap_err().code(),
        "unconfigured"
    );
    let backwards = query("1m", OPEN_MS, OPEN_MS);
    assert_eq!(
        feed.candles(&spot(&feed), backwards, &[session()])
            .unwrap_err()
            .code(),
        "bad_time"
    );
}

#[test]
fn an_option_reads_its_ltp_and_volume_and_the_untrusted_day_is_refused() {
    let feed = feed();
    let spot = Key::IndexSpot(
        crate::registry::key::Index::classified(Underlying::from_name("NIFTY").unwrap()).unwrap(),
    );
    let origin = Origin::of(&spot, None).unwrap();
    assert_eq!(fields_of(&spot, origin), [Field::SpotPrice]);
    assert_eq!(fields_of(&Key::IndiaVix, origin), [Field::Vix]);
    let start = (date!(2026 - 08 - 27)
        .midnight()
        .assume_offset(IST)
        .unix_timestamp()
        * 1000) as u64;
    let instrument = Instrument::resolve(&feed.registry, "1").unwrap();
    let asked = query("1m", start, start + DAY_MS - 1);
    assert_eq!(
        feed.candles(&[(instrument, origin)], asked, &[session()])
            .unwrap_err()
            .code(),
        "axis_untrusted"
    );
}

#[test]
fn a_read_told_to_stop_ends_before_its_next_day_and_is_refused_as_too_long() {
    let feed = feed();
    let start = (date!(2026 - 08 - 31)
        .midnight()
        .assume_offset(IST)
        .unix_timestamp()
        * 1000) as u64;
    let two_days = CandleQuery {
        allow_untrusted: true,
        ..query("1d", start, start + 2 * DAY_MS - 1)
    };
    let whole = feed.candles(&spot(&feed), two_days, &[session()]);
    assert_eq!(whole.unwrap().rows.len(), 2);
    let asked = Cell::new(0);
    let once_past_the_first_day = || {
        asked.set(asked.get() + 1);
        asked.get() > 1
    };
    let stopped = feed.candles_until(
        &spot(&feed),
        two_days,
        &[session()],
        &once_past_the_first_day,
    );
    assert_eq!(
        stopped.map(|_| ()).map_err(|error| error.code()),
        Err("span_too_large")
    );
    assert_eq!(asked.get(), 2);
}
