use crate::archive::chain::columns::Side;
use crate::candles::header::{CandleHeader, Instrument};
use crate::exchange::Exchange;
use crate::registry::candle_keys::{
    BSE_STOCK_FUTURE, LeftOut, NOT_A_TRADINGSYMBOL, OTHER_KIND, STOCK_OPTION,
};
use crate::registry::key::{Index, Key, is_stock_option_symbol, is_tradingsymbol};

const EQUITY_SUFFIX: &str = "-EQ";
const INDEX_KIND: &str = "index";
const EQUITY_KIND: &str = "equity";
const FUTURE_KIND: &str = "future";
const OPTION_KIND: &str = "option";

pub(crate) enum Holder {
    Index(Index),
    Stock(String, Exchange),
}

pub(crate) fn same_key(header: &CandleHeader, key: &Key) -> Result<Vec<Key>, LeftOut> {
    header
        .instruments
        .iter()
        .map(|item| match item.kind == INDEX_KIND && plain(item) {
            true => Ok(key.clone()),
            false => Err(LeftOut::NoKey(OTHER_KIND)),
        })
        .collect()
}

pub(crate) fn stock_keys(header: &CandleHeader, exchange: Exchange) -> Result<Vec<Key>, LeftOut> {
    header
        .instruments
        .iter()
        .filter(|item| !other_series(item, exchange))
        .map(|item| {
            if item.kind != EQUITY_KIND || !plain(item) {
                return Err(LeftOut::NoKey(OTHER_KIND));
            }
            let symbol =
                tradingsymbol_of(item, exchange).ok_or(LeftOut::NoKey(NOT_A_TRADINGSYMBOL))?;
            Ok(Key::Stock { symbol })
        })
        .collect()
}

fn other_series(item: &Instrument, exchange: Exchange) -> bool {
    let named = item
        .symbol
        .strip_prefix(exchange.name())
        .and_then(|rest| rest.strip_prefix(':'));
    item.kind == EQUITY_KIND && named.is_some_and(|named| !named.ends_with(EQUITY_SUFFIX))
}

pub(crate) fn derivative_keys(header: &CandleHeader, holder: &Holder) -> Result<Vec<Key>, LeftOut> {
    if let Holder::Stock(stock, _) = holder
        && *stock != header.name
    {
        return Err(LeftOut::Unclassified(header.name.clone()));
    }
    header
        .instruments
        .iter()
        .map(|item| derivative(item, holder))
        .collect()
}

fn derivative(item: &Instrument, holder: &Holder) -> Result<Key, LeftOut> {
    let other = || LeftOut::NoKey(OTHER_KIND);
    let expiry = item.expiry.ok_or_else(other)?;
    let side = match item.side.as_str() {
        "CE" => Some(Side::Call),
        "PE" => Some(Side::Put),
        "" => None,
        _ => return Err(other()),
    };
    match (item.kind.as_str(), side, holder) {
        (FUTURE_KIND, None, _) if item.strike_paise != 0 => Err(other()),
        (FUTURE_KIND, None, Holder::Index(index)) => Ok(Key::IndexFuture {
            index: *index,
            expiry,
        }),
        (FUTURE_KIND, None, Holder::Stock(symbol, exchange))
            if !Key::stock_future_stored(symbol, *exchange) =>
        {
            Err(LeftOut::NoKey(BSE_STOCK_FUTURE))
        }
        (FUTURE_KIND, None, Holder::Stock(symbol, exchange)) => Ok(Key::StockFuture {
            symbol: symbol.clone(),
            expiry,
            exchange: *exchange,
        }),
        (OPTION_KIND, Some(_), Holder::Stock(symbol, _)) if !is_stock_option_symbol(symbol) => {
            Err(LeftOut::NoKey(STOCK_OPTION))
        }
        (OPTION_KIND, Some(side), Holder::Stock(symbol, _)) if item.strike_paise > 0 => {
            Ok(Key::StockOption {
                symbol: symbol.clone(),
                expiry,
                strike_paise: item.strike_paise,
                side,
            })
        }
        (OPTION_KIND, Some(side), Holder::Index(index)) if item.strike_paise > 0 => {
            Ok(Key::IndexOption {
                index: *index,
                expiry,
                strike_paise: item.strike_paise,
                side,
            })
        }
        _ => Err(other()),
    }
}

fn plain(item: &Instrument) -> bool {
    item.expiry.is_none() && item.strike_paise == 0 && item.side.is_empty()
}

pub(crate) fn tradingsymbol_of(item: &Instrument, exchange: Exchange) -> Option<String> {
    if item.kind != EQUITY_KIND {
        return None;
    }
    let named = item
        .symbol
        .strip_prefix(exchange.name())?
        .strip_prefix(':')?;
    let symbol = named.strip_suffix(EQUITY_SUFFIX)?;
    is_tradingsymbol(symbol).then(|| symbol.to_string())
}
