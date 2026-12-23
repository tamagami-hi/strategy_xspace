use super::*;
use crate::archive::chain::day::DayColumns;
use crate::archive::chain::header::IST;
use crate::archive::layout::Underlying;
use crate::archive::support::fixtures;
use crate::exchange::Exchange;
use crate::feed::candle_pages::{Cut, PageAsk, walk};
use std::cell::Cell;
use time::macros::{date, time};

fn feed() -> Feed {
    Feed {
        archive: fixtures().join("archive"),
        store: None,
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

fn nifty_spot() -> InstrumentKey {
    crate::feed::address::parse_address("IDX:NSE:NIFTY").unwrap()
}

fn spot(feed: &Feed) -> Vec<(InstrumentKey, Origin)> {
    let _ = feed;
    let key = nifty_spot();
    let origin = Origin::of(&key, None).unwrap();
    vec![(key, origin)]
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
    let spot = nifty_spot();
    let vix = crate::feed::address::parse_address("IDX:NSE:INDIAVIX").unwrap();
    let origin = Origin::of(&spot, None).unwrap();
    assert_eq!(fields_of(&spot, origin), [Field::SpotPrice]);
    assert_eq!(fields_of(&vix, origin), [Field::Vix]);
    let start = (date!(2026 - 08 - 27)
        .midnight()
        .assume_offset(IST)
        .unix_timestamp()
        * 1000) as u64;
    let asked = query("1m", start, start + DAY_MS - 1);
    assert_eq!(
        feed.candles(&[(spot, origin)], asked, &[session()])
            .unwrap_err()
            .code(),
        "axis_untrusted"
    );
}

#[test]
fn a_late_derived_page_ends_after_its_first_day_with_its_cursor() {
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
        asked.get() >= 1
    };
    let instruments = spot(&feed);
    let plan = feed.derived_plan(&instruments, two_days).unwrap();
    let ask = PageAsk {
        from_ms: two_days.from_ms,
        to_ms: two_days.to_ms,
        after: None,
        rows: usize::MAX,
        bytes: usize::MAX,
    };
    let page = walk(
        &plan.dates(),
        ask,
        &|_| 1,
        &once_past_the_first_day,
        |date| feed.derived_day(&instruments, &plan, date, two_days, &[session()]),
    )
    .unwrap();
    assert_eq!(page.cut, Some(Cut::Time));
    assert_eq!(page.rows.len(), 1);
    assert_eq!(asked.get(), 1);
}

#[test]
fn twenty_instruments_of_one_origin_equal_one_at_a_time() {
    let feed = feed();
    let date = date!(2026 - 10 - 29);
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let day = DayColumns::open(&feed.archive, nifty, date, &[]).unwrap();
    let mut addresses = vec!["IDX:NSE:NIFTY".to_string(), "IDX:NSE:INDIAVIX".to_string()];
    for strike in day.strikes(0).iter().take(9) {
        for side in ["CE", "PE"] {
            let expiry = day.expiry_date();
            addresses.push(format!("OPT:NFO:NIFTY:{expiry}:{strike}:{side}"));
        }
    }
    assert_eq!(addresses.len(), 20);
    let instruments: Vec<(InstrumentKey, Origin)> = addresses
        .iter()
        .map(|address| {
            let key = crate::feed::address::parse_address(address).unwrap();
            (key, Origin::of(&key, None).unwrap())
        })
        .collect();
    let start = (date.midnight().assume_offset(IST).unix_timestamp() * 1000) as u64;
    let asked = CandleQuery {
        allow_untrusted: true,
        ..query("1m", start, start + DAY_MS - 1)
    };
    let together = feed.candles(&instruments, asked, &[session()]).unwrap();
    let mut alone = Candles::default();
    for (at, instrument) in instruments.iter().enumerate() {
        let one = feed
            .candles(std::slice::from_ref(instrument), asked, &[session()])
            .unwrap();
        alone.axis_untrusted |= one.axis_untrusted;
        alone.rows.extend(one.rows.into_iter().map(|candle| Candle {
            instrument: at,
            bar: candle.bar,
        }));
    }
    alone
        .rows
        .sort_by_key(|candle| (candle.bar.start, candle.instrument));
    let named: std::collections::BTreeSet<usize> = together
        .rows
        .iter()
        .map(|candle| candle.instrument)
        .collect();
    assert_eq!(named.len(), 20);
    assert_eq!(together, alone);
}
