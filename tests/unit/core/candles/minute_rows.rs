use super::{MinuteRow, Pricing, earlier_days, path_minute_rows};
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::parse_date;
use crate::archive::support::{named, write_day_file};
use crate::backtest::support::sessions;
use crate::candles::iv::{CandleIv, IvForm};
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathSource;
use crate::candles::read::read_chain;
use crate::candles::support::{OVERLAP_CHAIN, cas_week, ohlc, place};
use crate::clock::sources::SourceDays;
use crate::exchange::Exchange;
use crate::expr::MinuteSeries;
use crate::tables::{Segment, SessionRow};
use std::sync::Arc;
use time::Date;
use time::macros::{date, time};

const OPEN: u64 = 1_793_245_500;
const STRIKES: [i64; 5] = [2_410_000, 2_415_000, 2_420_000, 2_425_000, 2_430_000];
const MINUTES: u64 = 375;

fn frame(second: u64, spot: i64) -> Vec<u8> {
    let mut bytes = 1u32.to_le_bytes().to_vec();
    bytes.extend((second * 1_000).to_le_bytes());
    bytes.extend(0u64.to_le_bytes());
    bytes.extend(spot.to_le_bytes());
    bytes.extend(1_234i64.to_le_bytes());
    for (side, price) in [(0, 9_000i64), (1, 1_000)] {
        for vector in 0..15 {
            bytes.extend((STRIKES.len() as u64).to_le_bytes());
            for _ in STRIKES {
                let value = match vector {
                    0 => price,
                    2 => 1,
                    _ => 0,
                };
                bytes.extend(value.to_le_bytes());
            }
        }
        if side == 0 {
            bytes.extend((STRIKES.len() as u64).to_le_bytes());
            for strike in STRIKES {
                bytes.extend(strike.to_le_bytes());
            }
        }
    }
    bytes
}

fn base(minute: u64) -> i64 {
    2_420_000 + 100 * minute as i64
}

fn rows(missing: Option<u64>) -> Vec<MinuteRow> {
    let mut frames = Vec::new();
    for minute in (0..MINUTES).filter(|minute| Some(*minute) != missing) {
        let start = OPEN + 60 * minute;
        for (point, offset) in [0, -30, 30, 40].into_iter().enumerate() {
            frames.push(frame(
                start + 15 * (point as u64 + 1),
                base(minute) + offset,
            ));
        }
    }
    let root = tempfile::tempdir().unwrap();
    let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-29", "2026-11-03", &records);
    let on = parse_date("2026-10-29").unwrap();
    let chain = DayColumns::open(root.path(), named("NIFTY"), on, &WIRE_ORDER).unwrap();
    let iv = CandleIv::of(&read_chain(&ohlc(), &place(OVERLAP_CHAIN)).unwrap());
    let days = Arc::new(SourceDays::new(on, Some(chain), Vec::new()).with_candle_iv(iv));
    let sessions = [SessionRow {
        id: 1,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2024 - 10 - 01),
        verified: false,
        on_date: None,
    }];
    let pricing = Pricing {
        rates: &[],
        sessions: &sessions,
    };
    path_minute_rows(&days, Some(IvForm::Fyers), pricing)
}

#[test]
fn a_path_day_gives_one_row_a_session_minute_each_its_close_s_value() {
    let rows = rows(None);
    assert_eq!(rows.len(), MINUTES as usize);
    let first = &rows[0];
    assert_eq!(first.minute, 0);
    assert_eq!(first.spot, Some(base(0) + 40));
    assert_eq!(first.atm_straddle, Some(10_000));
    assert_eq!(first.min_straddle, Some(10_000));
    let fyers = (13.0 / 100.0 + 13.5 / 100.0) / 2.0;
    assert_eq!(first.atm_iv, Some(fyers));
    assert_eq!(rows[5].spot, Some(base(5) + 40));
    assert_eq!(rows[5].atm_iv, None);
    assert_eq!(rows[374].spot, Some(base(374) + 40));
}

#[test]
fn a_missing_minute_is_unknown_and_its_session_is_left_out_of_the_profile() {
    let full = rows(None);
    let gapped = rows(Some(100));
    let row = &gapped[100];
    assert_eq!((row.spot, row.atm_straddle, row.atm_iv), (None, None, None));
    assert_eq!(gapped[99].spot, Some(base(99) + 40));
    let next = date!(2026 - 10 - 30);
    let minutes = MINUTES as u16;
    assert!(earlier_days(&full, next, MinuteSeries::Spot, 1, minutes).is_some());
    assert_eq!(
        earlier_days(&gapped, next, MinuteSeries::Spot, 1, minutes),
        None
    );
}

const CAS_MONDAY: Date = date!(2026 - 08 - 10);
const CAS_TUESDAY: Date = date!(2026 - 08 - 11);
const CAS_WEDNESDAY: Date = date!(2026 - 08 - 12);
const CAS_THURSDAY: Date = date!(2026 - 08 - 13);
const SESSION_TO_15_40: u16 = 385;
const SPOT_TO_15_29: usize = 375;

fn cas_rows(on: Date) -> Vec<MinuteRow> {
    let source = PathSource::new(cas_week(), named("NIFTY"), PathOrder::Adverse)
        .unwrap()
        .with_iv(Some(IvForm::Fyers));
    let walked = Arc::new(source.walk(&source.read(on).unwrap()));
    let sessions = sessions();
    let pricing = Pricing {
        rates: &[],
        sessions: &sessions,
    };
    path_minute_rows(&walked, source.iv(), pricing)
}

#[test]
fn a_candle_days_rows_end_at_its_spots_last_candle_and_nothing_is_carried_past_it() {
    let rows = cas_rows(CAS_MONDAY);
    assert_eq!(rows.len(), SPOT_TO_15_29);
    assert!(
        rows.iter()
            .all(|row| usize::from(row.minute) < SPOT_TO_15_29)
    );
    let last = &rows[SPOT_TO_15_29 - 1];
    assert_eq!((last.minute, last.spot), (374, Some(2_500_000)));
    let iv = (12.0 + 374.0 / 1_000.0) / 100.0;
    assert_eq!(last.atm_iv, Some((iv + iv) / 2.0));
}

#[test]
fn a_session_whose_spot_ends_before_its_chain_is_complete_for_spikes_profile() {
    let rows: Vec<MinuteRow> = [CAS_MONDAY, CAS_TUESDAY]
        .into_iter()
        .flat_map(cas_rows)
        .collect();
    let lengths = |series| {
        earlier_days(&rows, CAS_WEDNESDAY, series, 2, SESSION_TO_15_40)
            .map(|days| days.iter().map(Vec::len).collect::<Vec<_>>())
    };
    let whole = Some(vec![SPOT_TO_15_29, SPOT_TO_15_29]);
    assert_eq!(lengths(MinuteSeries::AtmIv), whole);
    assert_eq!(lengths(MinuteSeries::Spot), whole);
}

#[test]
fn a_spot_candle_missing_inside_the_spots_span_leaves_the_session_out() {
    let gapped = cas_rows(CAS_WEDNESDAY);
    assert_eq!(gapped.len(), SPOT_TO_15_29);
    let row = &gapped[200];
    assert_eq!((row.spot, row.atm_iv), (None, None));
    for series in [MinuteSeries::AtmIv, MinuteSeries::Spot] {
        let found = earlier_days(&gapped, CAS_THURSDAY, series, 1, SESSION_TO_15_40);
        assert_eq!(found, None);
    }
}
