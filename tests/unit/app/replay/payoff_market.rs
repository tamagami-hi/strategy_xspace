use super::*;
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::iv::close_iv;
use ssp_core::tables::{RiskFreeRateRow, Segment, SessionRow};
use ssp_core::view::View;
use std::path::Path;
use time::macros::{date, time};

const AFTER: Date = date!(2026 - 10 - 29);
const BEFORE: Date = date!(2024 - 03 - 28);
const UNPRICED: usize = 4;

fn opened(name: &str, date: Date) -> CandleReplayDay {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/OHLC");
    let underlying = Underlying::from_name(name).unwrap();
    let ltp = [Column::Price(PriceField::Ltp)];
    CandleReplayDay::open_index(&root, underlying, date, &ltp).unwrap()
}

fn rates() -> Vec<RiskFreeRateRow> {
    vec![RiskFreeRateRow {
        id: 7,
        effective_from: date!(2024 - 01 - 01),
        rate_ppb: 55_000_000,
    }]
}

fn sessions() -> Vec<SessionRow> {
    let session = |exchange| SessionRow {
        id: 0,
        exchange,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2024 - 01 - 01),
        verified: false,
        on_date: None,
    };
    vec![session(Exchange::Nse), session(Exchange::Bse)]
}

fn tables<'a>(rates: &'a [RiskFreeRateRow], sessions: &'a [SessionRow], date: Date) -> Tables<'a> {
    let exchange = if date == BEFORE {
        Exchange::Bse
    } else {
        Exchange::Nse
    };
    Tables {
        rates,
        sessions,
        date,
        exchange: Some(exchange),
    }
}

#[test]
fn from_the_first_of_september_a_leg_without_fyers_iv_takes_black76_on_the_closes() {
    let day = opened("NIFTY", AFTER);
    let (rates, sessions) = (rates(), sessions());
    let second = day.second(0);
    let market = Market::of_candles(&day, second, &tables(&rates, &sessions, AFTER));
    let mut view = View::new(day.days());
    view.advance(second);
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let run = close_iv(&view.latest().unwrap(), Side::Call, UNPRICED, pricing).unwrap();
    let strike = day.strikes()[UNPRICED];
    assert_eq!(market.iv(Side::Call, strike), Ok(run));
    assert!(market.iv_computed(Side::Call, strike));
    let fyers = day.strikes()[0];
    assert_eq!(market.iv(Side::Call, fyers), Ok(0.125));
    assert!(!market.iv_computed(Side::Call, fyers));
    assert_eq!(market.iv_source, FYERS_OR_COMPUTED);
}

#[test]
fn a_leg_black76_cannot_price_names_its_cause() {
    let day = opened("NIFTY", AFTER);
    let sessions = sessions();
    let market = Market::of_candles(&day, day.second(0), &tables(&[], &sessions, AFTER));
    let strike = day.strikes()[UNPRICED];
    assert_eq!(
        market.iv(Side::Call, strike),
        Err(Cause::of(Unknown::NoRiskFreeRate))
    );
    assert!(!market.iv_computed(Side::Call, strike));
}

#[test]
fn before_the_first_of_september_a_leg_without_fyers_iv_takes_black76_on_the_closes_too() {
    let day = opened("SENSEX", BEFORE);
    let (rates, sessions) = (rates(), sessions());
    let second = day.second(0);
    let market = Market::of_candles(&day, second, &tables(&rates, &sessions, BEFORE));
    let mut view = View::new(day.days());
    view.advance(second);
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let run = close_iv(&view.latest().unwrap(), Side::Call, 0, pricing).unwrap();
    let strike = day.strikes()[0];
    assert_eq!(market.iv(Side::Call, strike), Ok(run));
    assert!(market.iv_computed(Side::Call, strike));
    assert_eq!(market.iv_source, FYERS_OR_COMPUTED);
}
