use crate::archive::chain::columns::Side as ChainSide;
use crate::costs::lots::Lot;
use crate::costs::support::tables;
use crate::exchange::Exchange;
use crate::instrument::InstrumentKey;
use crate::instrument::of_day::option_key;
use crate::results::fills::{FillReason, Side};
use crate::results::trades::OptionType;
use crate::sim::fill::Model;
use crate::sim::order::{Context, Order};
use crate::sim::quote::{Instrument, Quote, Quotes};
use std::cell::Cell;
use std::collections::BTreeMap;
use time::Date;
use time::macros::date;

pub const OPEN: u64 = 1_793_158_200;
pub const CLOSE: u64 = OPEN + 1_000;

pub fn instrument(security_id: u32, key: &str) -> Instrument {
    Instrument::new(security_id, InstrumentKey::parse(key).unwrap(), false).unwrap()
}

pub fn option(
    security_id: u32,
    underlying: &str,
    option_type: OptionType,
    strike_paise: i64,
    expiry: Date,
) -> Instrument {
    let side = match option_type {
        OptionType::Ce => ChainSide::Call,
        OptionType::Pe => ChainSide::Put,
    };
    let key = option_key(underlying, expiry, strike_paise, side).unwrap();
    Instrument::new(security_id, key, false).unwrap()
}

pub fn ce() -> Instrument {
    instrument(72, "OPT:NFO:NIFTY:2026-11-03:2500000:CE")
}

pub fn pe() -> Instrument {
    instrument(73, "OPT:NFO:NIFTY:2026-11-03:2500000:PE")
}

#[derive(Debug, Default)]
pub struct Script {
    quotes: BTreeMap<(u32, u64), Quote>,
    spots: BTreeMap<u64, i64>,
    now: Cell<u64>,
}

impl Script {
    pub fn quote(&mut self, instrument: Instrument, second: u64, ltp: i64, bid: i64, ask: i64) {
        let known = |price: i64| (price != 0).then_some(price);
        self.quotes.insert(
            (instrument.security_id, second),
            Quote {
                second,
                ltp: known(ltp),
                bid: known(bid),
                ask: known(ask),
                bid_qty: 1_800,
                ask_qty: 1_800,
                oi: None,
                volume: None,
            },
        );
    }

    pub fn trading(&mut self, instrument: Instrument, second: u64, oi: u64, volume: u64) {
        if let Some(quote) = self.quotes.get_mut(&(instrument.security_id, second)) {
            quote.oi = Some(oi);
            quote.volume = Some(volume);
        }
    }

    pub fn spot_at(&mut self, second: u64, paise: i64) {
        self.spots.insert(second, paise);
    }

    pub fn at_now(&self, second: u64) {
        self.now.set(second);
    }
}

impl Quotes for Script {
    fn at(&self, instrument: &Instrument, second: u64) -> Option<Quote> {
        (second <= self.now.get())
            .then(|| self.quotes.get(&(instrument.security_id, second)).copied())
            .flatten()
    }

    fn latest(&self, instrument: &Instrument) -> Option<Quote> {
        self.quotes
            .range((instrument.security_id, 0)..=(instrument.security_id, self.now.get()))
            .next_back()
            .map(|(_, quote)| *quote)
    }

    fn spot(&self, second: u64) -> Option<i64> {
        self.spots
            .range(..=second)
            .next_back()
            .map(|(_, paise)| *paise)
    }
}

pub fn context() -> Context<'static> {
    Context {
        date: date!(2026 - 10 - 29),
        exchange: Exchange::Nse,
        close_second: CLOSE,
        tables: tables(true),
        model: Model::NEXT_TOUCH,
    }
}

pub fn order(instrument: Instrument, leg: u16, side: Side, reason: FillReason) -> Order {
    Order {
        leg,
        instrument,
        side,
        lots: 1,
        lot: Lot {
            size: 65,
            verified: false,
            row: 2,
        },
        reason,
        re_entry_count: 0,
        vix: Some(1_525),
    }
}
