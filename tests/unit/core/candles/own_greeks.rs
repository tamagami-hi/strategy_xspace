use super::*;
use crate::archive::chain::columns::{Column, PriceField};
use crate::archive::layout::Underlying;
use crate::candles::replay_day::CandleReplayDay;
use crate::exchange::Exchange;
use crate::greeks::black76;
use crate::tables::{RiskFreeRateRow, Segment, SessionRow};
use crate::whatif::expiry_afternoon::{self, DAY, DEEP, DEEPER, MINUTE, QUIET};
use crate::whatif::whatif_files::strikes;
use time::macros::{date, time};

struct Afternoon {
    day: CandleReplayDay,
    rates: Vec<RiskFreeRateRow>,
    sessions: Vec<SessionRow>,
}

fn afternoon() -> Afternoon {
    let candles = tempfile::tempdir().unwrap();
    expiry_afternoon::write(candles.path());
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let ltp = [Column::Price(PriceField::Ltp)];
    let session = SessionRow {
        id: 0,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2019 - 01 - 01),
        verified: false,
        on_date: None,
    };
    let rate = RiskFreeRateRow {
        id: 7,
        effective_from: date!(2019 - 01 - 01),
        rate_ppb: 60_000_000,
    };
    Afternoon {
        day: CandleReplayDay::open_index(candles.path(), nifty, DAY, &ltp).unwrap(),
        rates: vec![rate],
        sessions: vec![session],
    }
}

impl Afternoon {
    fn closes(&self) -> CloseGreeks {
        let pricing = Pricing {
            rates: &self.rates,
            sessions: &self.sessions,
        };
        CloseGreeks::at(self.day.days(), self.day.second(MINUTE), pricing)
    }

    fn close(&self, side: Side, strike: i64) -> f64 {
        let cell = self.day.leg(MINUTE, side, at(strike)).unwrap();
        let saved = (
            expiry_afternoon::SAVED_IV_PERCENT,
            expiry_afternoon::SAVED_DELTA,
        );
        assert_eq!((cell.iv(), cell.delta()), (Some(saved.0), Some(saved.1)));
        cell.close().unwrap() as f64 / 100.0
    }
}

fn at(strike: i64) -> usize {
    strikes().binary_search(&strike).unwrap()
}

#[test]
fn the_own_iv_gives_back_the_close_whatever_iv_the_candle_carries() {
    let made = afternoon();
    let closes = made.closes();
    let pricing = closes.pricing().unwrap();
    for (side, strike) in [
        (Side::Call, 2_500_000),
        (Side::Put, 2_500_000),
        (Side::Put, 2_485_000),
    ] {
        let own = closes.own(side, at(strike)).unwrap();
        assert!(!own.other_side);
        assert!(own.greeks.iv > 0.1, "{own:?}");
        let (forward, strike_rupees) = (pricing.forward_paise / 100.0, strike as f64 / 100.0);
        let (years, rate) = (pricing.years, pricing.rate);
        let priced = black76(side, forward, strike_rupees, years, rate, own.greeks.iv).unwrap();
        let close = made.close(side, strike);
        assert!((priced.price - close).abs() < 1e-9, "{priced:?} {close}");
        assert_eq!(priced.delta, own.greeks.delta);
    }
}

#[test]
fn a_close_below_what_the_option_is_worth_exercised_takes_the_iv_of_the_other_side() {
    let made = afternoon();
    let closes = made.closes();
    let call = closes.own(Side::Call, at(DEEP)).unwrap();
    let put = closes.own(Side::Put, at(DEEP)).unwrap();
    assert_eq!((call.other_side, put.other_side), (true, false));
    assert_eq!(call.greeks.iv, put.greeks.iv);
    let pricing = closes.pricing().unwrap();
    let discount = (-pricing.rate * pricing.years).exp();
    let apart = call.greeks.delta - put.greeks.delta;
    assert!((apart - discount).abs() < 1e-9, "{call:?} {put:?}");
    assert_eq!(
        closes.greeks(Side::Call, at(DEEP)),
        Err(Unknown::UnderIntrinsic)
    );
}

#[test]
fn where_the_other_side_has_none_either_the_option_names_its_own_cause() {
    let closes = afternoon().closes();
    assert_eq!(
        closes.own(Side::Call, at(DEEPER)),
        Err(Unknown::UnderIntrinsic)
    );
    assert_eq!(
        closes.own(Side::Put, at(DEEPER)),
        Err(Unknown::OverUpperBound)
    );
}

#[test]
fn an_option_that_did_not_trade_in_the_minute_takes_nothing_from_the_other_side() {
    let closes = afternoon().closes();
    assert_eq!(closes.own(Side::Call, at(QUIET)), Err(Unknown::NoQuote));
    assert!(closes.own(Side::Put, at(QUIET)).is_ok());
}
