use super::*;
use crate::candles::support::{OVERLAP_CHAIN, candle_fixtures, copied, ohlc, place};
use crate::exchange::Exchange;
use crate::tables::{RiskFreeRateRow, Segment as TableSegment, SessionRow};
use time::macros::{date, datetime, time};

const OVERLAP: Date = date!(2026 - 10 - 29);

fn sessions() -> Vec<SessionRow> {
    let session = |exchange| SessionRow {
        id: 0,
        exchange,
        segment: TableSegment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2024 - 01 - 01),
        verified: false,
        on_date: None,
    };
    vec![session(Exchange::Nse), session(Exchange::Bse)]
}

fn rates() -> Vec<RiskFreeRateRow> {
    vec![RiskFreeRateRow {
        id: 7,
        effective_from: date!(2024 - 01 - 01),
        rate_ppb: 55_000_000,
    }]
}

fn at(text: time::OffsetDateTime) -> u64 {
    u64::try_from(text.unix_timestamp()).unwrap() * MILLIS
}

fn ask(ts_ms: u64, strikes: Strikes, greeks: bool) -> ChainAsk {
    ChainAsk {
        ts_ms,
        strikes,
        greeks,
    }
}

fn chain(root: &std::path::Path, name: &str, asked: ChainAsk) -> Result<CandleChain, FeedError> {
    let (rates, sessions) = (rates(), sessions());
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    CandleFiles {
        root: root.to_path_buf(),
    }
    .chain_at(name, asked, pricing)
}

#[test]
fn the_chain_is_the_last_minute_closed_by_ts_with_every_strike_and_side() {
    let asked = at(datetime!(2026-10-29 09:18:30 +05:30));
    let read = chain(&ohlc(), "NIFTY", ask(asked, Strikes::All, false)).unwrap();
    assert_eq!(read.ts_ms, at(datetime!(2026-10-29 09:18:00 +05:30)));
    let day = read_chain(&ohlc(), &place(OVERLAP_CHAIN)).unwrap();
    let minute = day
        .reading
        .frames
        .iter()
        .find(|frame| frame.timestamp_ms + MINUTE_MS == read.ts_ms)
        .unwrap();
    assert_eq!(read.expiry, day.header.expiry_date);
    assert_eq!(read.strikes.len(), minute.strikes.len());
    for (position, row) in read.strikes.iter().enumerate() {
        assert_eq!(row.strike_paise, minute.strikes[position]);
        assert_eq!(row.call.cell, minute.calls[position]);
        assert_eq!(row.put.cell, minute.puts[position]);
        assert!(row.call.greeks.is_none());
    }
    assert_eq!(read.spot_paise, minute.spot.close());
    assert_eq!(read.vix_x100, minute.vix.close());
}

#[test]
fn before_the_first_minute_closes_there_is_no_chain() {
    let early = at(datetime!(2026-10-29 09:15:30 +05:30));
    let refused = chain(&ohlc(), "NIFTY", ask(early, Strikes::All, false)).unwrap_err();
    assert_eq!(refused.code(), "no_data");
    let none = at(datetime!(2026-10-30 10:00:00 +05:30));
    let missing = chain(&ohlc(), "NIFTY", ask(none, Strikes::All, false)).unwrap_err();
    assert_eq!(missing.code(), "no_data");
    assert!(missing.to_string().contains("no chain of NIFTY"));
}

#[test]
fn an_index_s_iv_and_delta_are_the_dashboard_s_candle_greeks_computed_marks_included() {
    let asked = at(datetime!(2026-10-29 09:18:30 +05:30));
    let read = chain(&ohlc(), "NIFTY", ask(asked, Strikes::All, true)).unwrap();
    let underlying = Underlying::from_name("NIFTY").unwrap();
    let day = CandleReplayDay::open_index(&ohlc(), underlying, OVERLAP, &LAST_PRICES).unwrap();
    let (rates, sessions) = (rates(), sessions());
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let second = asked / MILLIS;
    let frame = day.closed_by(second).unwrap();
    let greeks = CandleGreeks::at(day.days(), second, pricing);
    let mut computed = 0;
    for (position, row) in read.strikes.iter().enumerate() {
        for (side, leg) in [(Side::Call, &row.call), (Side::Put, &row.put)] {
            let cell = day.leg(frame, side, position).unwrap_or_default();
            let expected = greeks.side(cell, side, position);
            assert_eq!(leg.greeks, Some(expected), "{position} {side:?}");
            computed += usize::from(expected.iv_computed);
        }
    }
    assert!(computed > 0, "the fixture has a leg FYERS left unpriced");
}

#[test]
fn a_stock_s_chain_carries_fyers_values_only() {
    let sids = candle_fixtures().join("SIDS");
    let asked = at(datetime!(2026-10-29 15:30:00 +05:30));
    let read = chain(&sids, "M&M", ask(asked, Strikes::All, true)).unwrap();
    assert!(!read.strikes.is_empty());
    for row in &read.strikes {
        for leg in [&row.call, &row.put] {
            let greeks = leg.greeks.unwrap();
            assert!(!greeks.iv_computed && !greeks.delta_computed);
            let lacking = leg.cell.exists() && (greeks.iv.is_none() || greeks.delta.is_none());
            assert_eq!(leg.not_computed, lacking);
        }
    }
}

#[test]
fn atm_plus_minus_n_is_around_the_spot_and_stops_at_the_axis_edge() {
    let asked = at(datetime!(2026-10-29 09:18:30 +05:30));
    let all = chain(&ohlc(), "NIFTY", ask(asked, Strikes::All, false)).unwrap();
    let near = chain(&ohlc(), "NIFTY", ask(asked, Strikes::Atm(2), false)).unwrap();
    let strikes: Vec<i64> = all.strikes.iter().map(|row| row.strike_paise).collect();
    let atm = atm_of(&strikes, all.spot_paise.unwrap()).unwrap();
    let expected: Vec<i64> = strikes[atm - 2..=atm + 2].to_vec();
    let found: Vec<i64> = near.strikes.iter().map(|row| row.strike_paise).collect();
    assert_eq!(found, expected);
    let edge = chain(&ohlc(), "NIFTY", ask(asked, Strikes::Atm(10_000), false)).unwrap();
    assert_eq!(edge.strikes.len(), strikes.len());
}

const M_M_CHAIN: &str = "1MIN/CHAIN/NSE/M_M/2026/2026-10-29.bin.zst";
const SPOT_PRICES_AT: usize = 4 + 8 + 8 + 1;

fn with_the_cash_price_halved() -> tempfile::TempDir {
    let root = copied(&candle_fixtures().join("SIDS"));
    let path = root.path().join(M_M_CHAIN);
    let mut body = zstd::decode_all(&std::fs::read(&path).unwrap()[..]).unwrap();
    let mut at = 0;
    let mut header = true;
    while at < body.len() {
        let size = u32::from_le_bytes(body[at..at + 4].try_into().unwrap()) as usize;
        at += 4;
        if !header {
            for price in 0..4 {
                let from = at + SPOT_PRICES_AT + price * 8;
                let value = i64::from_le_bytes(body[from..from + 8].try_into().unwrap());
                body[from..from + 8].copy_from_slice(&(value / 2).to_le_bytes());
            }
        }
        header = false;
        at += size;
    }
    std::fs::write(&path, zstd::encode_all(&body[..], 3).unwrap()).unwrap();
    root
}

#[test]
fn a_stock_whose_cash_price_lies_outside_its_strikes_says_so_and_what_likely_did_it() {
    let root = with_the_cash_price_halved();
    let asked = at(datetime!(2026-10-29 15:30:00 +05:30));
    let all = chain(root.path(), "M&M", ask(asked, Strikes::All, false)).unwrap();
    let (lowest, highest) = (
        all.strikes.first().unwrap().strike_paise,
        all.strikes.last().unwrap().strike_paise,
    );
    assert!(all.spot_paise.unwrap() < lowest);
    let refused = chain(root.path(), "M&M", ask(asked, Strikes::Atm(5), false)).unwrap_err();
    assert_eq!((refused.code(), refused.status()), ("no_data", 404));
    let said = refused.to_string();
    let expected = format!(
        "M&M's cash price of {} paise lies outside the strikes listed that day, {lowest} to \
         {highest} paise, so no strike is at the money. This happens before a split or bonus: the \
         cash candles are adjusted for it and the strikes are not. Ask strikes=all and choose the \
         strikes by price",
        all.spot_paise.unwrap(),
    );
    assert_eq!(said, expected);
}

#[test]
fn an_index_off_its_strikes_blames_no_split() {
    let refused = window(&[100, 200, 300], Some(500), Strikes::Atm(1)).unwrap_err();
    let said = refused.to_string();
    assert_eq!(said, NoAtm::OffAxis.words());
    let unknown = window(&[100, 200, 300], None, Strikes::Atm(1)).unwrap_err();
    assert_eq!(unknown.to_string(), "no spot to find the money by");
}
