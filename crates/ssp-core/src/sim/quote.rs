use crate::archive::chain::columns::{PriceField, QuantityField, Side as ChainSide};
use crate::results::fills::Side;
use crate::results::trades::OptionType;
use crate::view::{Snapshot, View};
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Instrument {
    pub security_id: u32,
    pub option_type: OptionType,
    pub strike_paise: i64,
    pub expiry: Date,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quote {
    pub second: u64,
    pub ltp: Option<i64>,
    pub bid: Option<i64>,
    pub ask: Option<i64>,
    pub bid_qty: u64,
    pub ask_qty: u64,
}

impl Quote {
    pub fn touch(&self, side: Side) -> Option<(i64, u64)> {
        match side {
            Side::Buy => self.ask.map(|ask| (ask, self.ask_qty)),
            Side::Sell => self.bid.map(|bid| (bid, self.bid_qty)),
        }
    }
}

pub trait Quotes {
    fn at(&self, instrument: &Instrument, second: u64) -> Option<Quote>;
    fn latest(&self, instrument: &Instrument) -> Option<Quote>;
}

fn chain_side(option_type: OptionType) -> ChainSide {
    match option_type {
        OptionType::Ce => ChainSide::Call,
        OptionType::Pe => ChainSide::Put,
    }
}

pub fn quote_of(snapshot: &Snapshot<'_>, instrument: &Instrument) -> Option<Quote> {
    let position = snapshot.position_of(instrument.strike_paise)?;
    let side = chain_side(instrument.option_type);
    if snapshot.expiry_date() != instrument.expiry
        || snapshot.security_id(side, position) != Some(instrument.security_id)
    {
        return None;
    }
    Some(Quote {
        second: snapshot.second(),
        ltp: snapshot.price(side, PriceField::Ltp, position),
        bid: snapshot.price(side, PriceField::Bid, position),
        ask: snapshot.price(side, PriceField::Ask, position),
        bid_qty: snapshot.quantity(side, QuantityField::BidQty, position),
        ask_qty: snapshot.quantity(side, QuantityField::AskQty, position),
    })
}

impl Quotes for View<'_> {
    fn at(&self, instrument: &Instrument, second: u64) -> Option<Quote> {
        quote_of(&View::at(self, second)?, instrument)
    }

    fn latest(&self, instrument: &Instrument) -> Option<Quote> {
        quote_of(&View::latest(self)?, instrument)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/quote.rs"]
mod tests;
