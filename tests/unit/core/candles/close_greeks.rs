use super::*;
use crate::archive::chain::columns::{Column, PriceField};
use crate::archive::layout::Underlying;
use crate::candles::frame::{EVERY_FLAG, WITHOUT_GREEKS};
use crate::candles::iv::close_iv;
use crate::candles::replay_day::CandleReplayDay;
use crate::candles::support::ohlc;
use crate::exchange::Exchange;
use crate::tables::{RiskFreeRateRow, Segment, SessionRow};
use time::macros::time;

const AFTER: Date = date!(2026 - 10 - 29);
const BEFORE: Date = date!(2026 - 08 - 31);
const UNPRICED_CALL: usize = 4;
const GREEKS: Greeks = Greeks {
    iv: 0.2,
    delta: 0.3,
    gamma: 0.001,
    theta: -4.0,
    vega: 6.0,
    rho: 0.1,
};

fn cell(flags: u8) -> Cell {
    Cell {
        flags,
        open: 1_000,
        high: 1_150,
        low: 900,
        close: 1_040,
        volume: 75,
        oi: 50_000,
        greeks: [12.5, 0.75, 0.002, -3.5, 6.25],
    }
}

fn without(flag: u8) -> Cell {
    let mut held = cell(EVERY_FLAG & !flag);
    let at = crate::candles::frame::GREEK_FLAGS
        .iter()
        .position(|greek| *greek == flag)
        .unwrap();
    held.greeks[at] = 0.0;
    held
}

fn unpriced() -> Cell {
    Cell {
        greeks: [0.0; 5],
        ..cell(WITHOUT_GREEKS)
    }
}

fn sessions() -> Vec<SessionRow> {
    vec![SessionRow {
        id: 0,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2026 - 01 - 01),
        verified: false,
        on_date: None,
    }]
}

fn rates() -> Vec<RiskFreeRateRow> {
    vec![RiskFreeRateRow {
        id: 7,
        effective_from: date!(2026 - 01 - 01),
        rate_ppb: 55_000_000,
    }]
}

fn overlap() -> CandleReplayDay {
    let ltp = [Column::Price(PriceField::Ltp)];
    let nifty = Underlying::from_name("NIFTY").unwrap();
    CandleReplayDay::open_index(&ohlc(), nifty, AFTER, &ltp).unwrap()
}

#[test]
fn a_candle_without_fyers_greeks_from_the_first_of_september_takes_them_computed() {
    let read = side_greeks(unpriced(), AFTER, || Ok(GREEKS));
    assert_eq!((read.iv, read.delta), (Some(0.2), Some(0.3)));
    assert!(read.iv_computed && read.delta_computed);
    assert_eq!(read.missing, None);
    let first = side_greeks(unpriced(), COMPUTED_FROM, || Ok(GREEKS));
    assert!(first.iv_computed, "{first:?}");
}

#[test]
fn the_same_candle_before_the_first_of_september_stays_fyers_none() {
    let read = side_greeks(unpriced(), BEFORE, || Ok(GREEKS));
    assert_eq!((read.iv, read.delta), (None, None));
    assert!(!read.iv_computed && !read.delta_computed);
    assert_eq!(read.missing.map(Missing::code), Some("fyers_none"));
}

#[test]
fn a_candle_with_fyers_greeks_is_read_as_it_is_and_nothing_is_computed() {
    for date in [BEFORE, AFTER] {
        let read = side_greeks(cell(EVERY_FLAG), date, || unreachable!());
        assert_eq!((read.iv, read.delta), (Some(0.125), Some(0.75)));
        assert!(!read.iv_computed && !read.delta_computed);
        assert_eq!(read.missing, None);
    }
    let none = side_greeks(Cell::default(), AFTER, || unreachable!());
    assert_eq!(none, SideGreeks::default());
}

#[test]
fn each_value_fyers_lacks_is_computed_alone_and_marked() {
    let no_iv = side_greeks(without(crate::candles::frame::IV), AFTER, || Ok(GREEKS));
    assert_eq!((no_iv.iv, no_iv.delta), (Some(0.2), Some(0.75)));
    assert!(no_iv.iv_computed && !no_iv.delta_computed);
    let before = side_greeks(without(crate::candles::frame::IV), BEFORE, || Ok(GREEKS));
    assert_eq!((before.iv, before.delta), (None, Some(0.75)));
    assert_eq!(before.missing, Some(Missing::Fyers));
}

#[test]
fn where_black76_cannot_price_the_cause_is_named() {
    let read = side_greeks(unpriced(), AFTER, || Err(Unknown::UnderIntrinsic));
    assert_eq!((read.iv, read.delta), (None, None));
    assert!(!read.iv_computed && !read.delta_computed);
    assert_eq!(read.missing.map(Missing::code), Some("under_intrinsic"));
}

#[test]
fn close_greeks_are_black76_on_the_closes_as_a_black76_run_reads_them() {
    let day = overlap();
    let (rates, sessions) = (rates(), sessions());
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let second = day.second(0);
    let computed = CloseGreeks::at(day.days(), second, pricing);
    let greeks = computed.greeks(Side::Call, UNPRICED_CALL);
    let mut view = View::new(day.days());
    view.advance(second);
    let snapshot = view.latest().unwrap();
    let run = close_iv(&snapshot, Side::Call, UNPRICED_CALL, pricing);
    assert_eq!(greeks.map(|greeks| greeks.iv), run);
    let [iv, delta] = greeks.map_or([0.0; 2], |greeks| [greeks.iv, greeks.delta]);
    assert!(0.0 < iv && iv < 2.0, "{greeks:?}");
    assert!(0.0 < delta && delta < 0.5, "{greeks:?}");
    let no_rate = Pricing {
        rates: &[],
        sessions: &sessions,
    };
    let unrated = CloseGreeks::at(day.days(), second, no_rate);
    assert_eq!(
        unrated.greeks(Side::Call, UNPRICED_CALL),
        Err(Unknown::NoRiskFreeRate)
    );
    let before = CloseGreeks::at(day.days(), second - 1, pricing);
    assert_eq!(
        before.greeks(Side::Call, UNPRICED_CALL),
        Err(Unknown::NoQuote)
    );
}

#[test]
fn a_candle_day_computes_only_from_the_first_of_september() {
    let day = overlap();
    let (rates, sessions) = (rates(), sessions());
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let greeks = CandleGreeks::at(day.days(), day.second(0), pricing);
    assert!(greeks.computing());
    let cell = day.leg(0, Side::Call, UNPRICED_CALL).unwrap();
    let read = greeks.side(cell, Side::Call, UNPRICED_CALL);
    let close = CloseGreeks::at(day.days(), day.second(0), pricing);
    let computed = close.greeks(Side::Call, UNPRICED_CALL).unwrap();
    assert_eq!(
        (read.iv, read.delta),
        (Some(computed.iv), Some(computed.delta))
    );
    assert!(read.iv_computed && read.delta_computed);
}
