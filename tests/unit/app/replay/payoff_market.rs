use super::*;
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use ssp_core::tables::{RiskFreeRateRow, Segment, SessionRow};
use std::path::Path;
use time::macros::{date, time};

const AFTER: Date = date!(2026 - 10 - 29);
const BEFORE: Date = date!(2024 - 03 - 28);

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

fn every_option(day: &CandleReplayDay) -> Vec<(Side, i64)> {
    let strikes = day.strikes().iter();
    strikes
        .flat_map(|strike| [(Side::Call, *strike), (Side::Put, *strike)])
        .collect()
}

#[test]
fn every_option_takes_our_own_iv_on_the_closes_and_never_the_one_fyers_saved() {
    let (mut own_sides, mut other_sides) = (0, 0);
    for (name, date) in [("NIFTY", AFTER), ("SENSEX", BEFORE)] {
        let day = opened(name, date);
        let (rates, sessions) = (rates(), sessions());
        let second = day.second(0);
        let wanted = every_option(&day);
        let tables = tables(&rates, &sessions, date);
        let market = Market::of_candles(&day, second, &tables, &wanted);
        let pricing = Pricing {
            rates: &rates,
            sessions: &sessions,
        };
        let closes = CloseGreeks::at(day.days(), second, pricing);
        for (side, strike) in wanted {
            let position = day.strikes().binary_search(&strike).unwrap();
            let own = closes.own(side, position);
            let iv = own.map(|own| own.greeks.iv);
            assert_eq!(market.iv(side, strike), iv.map_err(close_cause));
            let other_side = own.is_ok_and(|own| own.other_side);
            assert_eq!(market.takes_the_other_side(side, strike), other_side);
            own_sides += usize::from(own.is_ok_and(|own| !own.other_side));
            other_sides += usize::from(other_side);
            let saved = day.leg(0, side, position).unwrap().iv();
            if let (Ok(iv), Some(saved)) = (iv, saved) {
                assert_ne!(iv, saved / 100.0, "{name} {side:?} {strike}");
            }
        }
        assert_eq!(
            (market.iv_source, market.forward_source),
            (OWN, Some(FROM_CLOSES))
        );
        let forward = closes.pricing().unwrap().forward_paise / 100.0;
        assert_eq!(market.forward, Ok(forward));
    }
    assert!(
        own_sides > 0 && other_sides > 0,
        "{own_sides} {other_sides}"
    );
}

#[test]
fn an_option_that_cannot_be_priced_names_its_cause_and_shows_no_figure() {
    let day = opened("NIFTY", AFTER);
    let sessions = sessions();
    let without_rates = tables(&[], &sessions, AFTER);
    let wanted = every_option(&day);
    let market = Market::of_candles(&day, day.second(0), &without_rates, &wanted);
    let cause = Cause::of(Unknown::NoRiskFreeRate);
    for (side, strike) in wanted {
        assert_eq!(market.iv(side, strike), Err(cause.clone()));
        assert!(!market.takes_the_other_side(side, strike));
    }
    assert_eq!(market.forward, Err(cause));
    let rates = rates();
    let tables = tables(&rates, &sessions, AFTER);
    let no_candle = (Side::Call, day.strikes()[0]);
    let market = Market::of_candles(&day, day.second(2), &tables, &[no_candle]);
    let why = market.iv(no_candle.0, no_candle.1).unwrap_err();
    assert_eq!((why.code, why.words.as_str()), ("no_quote", NOT_TRADED));
}
