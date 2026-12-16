use crate::archive::chain::columns::Side as ChainSide;
use crate::archive::layout::MatrixKind;
use crate::exchange::{self, UnderlyingKind, exchange_of};
use crate::instrument::error::KeyError;
use crate::instrument::key::{Exchange, InstrumentKey, Kind, OptionSide};
use crate::instrument::symbol::Symbol;
use time::Date;

pub fn stocks_exchange(symbol: &str) -> exchange::Exchange {
    exchange_of(UnderlyingKind::Stock, symbol)
        .expect("the classifier has a row for India VIX and one for every stock")
}

fn index_venue(underlying: &str) -> Option<exchange::Exchange> {
    exchange_of(UnderlyingKind::Index, underlying)
}

fn not_an_index(underlying: &str, kind: Kind) -> KeyError {
    match Symbol::new(underlying) {
        Ok(name) => KeyError::KindMismatch {
            name,
            kind,
            index: false,
        },
        Err(error) => error,
    }
}

pub fn option_key(
    underlying: &str,
    expiry: Date,
    strike_paise: i64,
    side: ChainSide,
) -> Result<InstrumentKey, KeyError> {
    let (kind, venue) = match index_venue(underlying) {
        Some(venue) => (Kind::Opt, venue),
        None => (Kind::Sopt, stocks_exchange(underlying)),
    };
    InstrumentKey::new(
        kind,
        Exchange::derivatives(venue),
        underlying,
        Some(expiry),
        strike_paise,
        OptionSide::from(side),
    )
}

pub fn future_key(
    underlying: &str,
    expiry: Date,
    kind: MatrixKind,
    stocks_futures: Option<exchange::Exchange>,
) -> Result<InstrumentKey, KeyError> {
    let (kind, venue) = match kind {
        MatrixKind::IndexFno => (
            Kind::Fut,
            index_venue(underlying).ok_or_else(|| not_an_index(underlying, Kind::Fut))?,
        ),
        MatrixKind::Stocks => (
            Kind::Sfut,
            stocks_futures.unwrap_or_else(|| stocks_exchange(underlying)),
        ),
    };
    InstrumentKey::new(
        kind,
        Exchange::derivatives(venue),
        underlying,
        Some(expiry),
        0,
        OptionSide::None,
    )
}

pub fn spot_key(underlying: &str, kind: MatrixKind) -> Result<InstrumentKey, KeyError> {
    let (kind, venue) = match kind {
        MatrixKind::IndexFno => (
            Kind::Idx,
            index_venue(underlying).ok_or_else(|| not_an_index(underlying, Kind::Idx))?,
        ),
        MatrixKind::Stocks => (Kind::Eq, stocks_exchange(underlying)),
    };
    InstrumentKey::new(
        kind,
        Exchange::cash(venue),
        underlying,
        None,
        0,
        OptionSide::None,
    )
}
