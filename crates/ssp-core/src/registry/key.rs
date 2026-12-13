use crate::archive::chain::columns::Side;
use crate::archive::layout::{Underlying, parse_date};
use crate::exchange::{Exchange, INDIA_VIX, UnderlyingKind, exchange_of};
use crate::registry::error::BadRecord;
use time::Date;

const SEPARATOR: &str = ":";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SecurityKind {
    IndexSpot,
    IndiaVix,
    IndexOption,
    IndexFuture,
    Stock,
    StockFuture,
    StockOption,
}

impl SecurityKind {
    pub const ALL: [Self; 7] = [
        Self::IndexSpot,
        Self::IndiaVix,
        Self::IndexOption,
        Self::IndexFuture,
        Self::Stock,
        Self::StockFuture,
        Self::StockOption,
    ];

    pub fn code(self) -> u8 {
        match self {
            Self::IndexSpot => 1,
            Self::IndiaVix => 2,
            Self::IndexOption => 3,
            Self::IndexFuture => 4,
            Self::Stock => 5,
            Self::StockFuture => 6,
            Self::StockOption => 7,
        }
    }

    pub fn stored_code(self) -> u8 {
        match self {
            Self::StockOption => Self::IndexOption.code(),
            other => other.code(),
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::IndexSpot => "index_spot",
            Self::IndiaVix => "india_vix",
            Self::IndexOption => "index_option",
            Self::IndexFuture => "index_future",
            Self::Stock => "stock",
            Self::StockFuture => "stock_future",
            Self::StockOption => "stock_option",
        }
    }

    fn underlying_kind(self) -> UnderlyingKind {
        match self {
            Self::IndexSpot | Self::IndiaVix | Self::IndexOption | Self::IndexFuture => {
                UnderlyingKind::Index
            }
            Self::Stock | Self::StockFuture | Self::StockOption => UnderlyingKind::Stock,
        }
    }

    fn on_derivatives_segment(self) -> bool {
        matches!(
            self,
            Self::IndexOption | Self::IndexFuture | Self::StockFuture | Self::StockOption
        )
    }

    pub fn prefix(self) -> &'static str {
        match self {
            Self::IndexSpot | Self::IndiaVix => "IDX",
            Self::IndexOption | Self::StockOption => "OPT",
            Self::IndexFuture | Self::StockFuture => "FUT",
            Self::Stock => "EQ",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Index {
    pub underlying: Underlying,
    pub exchange: Exchange,
}

impl Index {
    pub fn classified(underlying: Underlying) -> Option<Self> {
        exchange_of(UnderlyingKind::Index, underlying.name()).map(|exchange| Self {
            underlying,
            exchange,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Key {
    IndexSpot(Index),
    IndiaVix,
    IndexOption {
        index: Index,
        expiry: Date,
        strike_paise: i64,
        side: Side,
    },
    IndexFuture {
        index: Index,
        expiry: Date,
    },
    Stock {
        symbol: String,
    },
    StockFuture {
        symbol: String,
        expiry: Date,
    },
    StockOption {
        symbol: String,
        expiry: Date,
        strike_paise: i64,
        side: Side,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyParts<'a> {
    pub exchange: &'a str,
    pub symbol: &'a str,
    pub expiry: &'a str,
    pub strike_paise: i64,
    pub side: u8,
    pub kind: u8,
}

impl Key {
    pub fn kind(&self) -> SecurityKind {
        match self {
            Self::IndexSpot(_) => SecurityKind::IndexSpot,
            Self::IndiaVix => SecurityKind::IndiaVix,
            Self::IndexOption { .. } => SecurityKind::IndexOption,
            Self::IndexFuture { .. } => SecurityKind::IndexFuture,
            Self::Stock { .. } => SecurityKind::Stock,
            Self::StockFuture { .. } => SecurityKind::StockFuture,
            Self::StockOption { .. } => SecurityKind::StockOption,
        }
    }

    pub fn exchange(&self) -> Exchange {
        match self {
            Self::IndexSpot(index)
            | Self::IndexOption { index, .. }
            | Self::IndexFuture { index, .. } => index.exchange,
            Self::IndiaVix => always_classified(UnderlyingKind::Index, INDIA_VIX),
            Self::Stock { symbol }
            | Self::StockFuture { symbol, .. }
            | Self::StockOption { symbol, .. } => always_classified(UnderlyingKind::Stock, symbol),
        }
    }

    pub fn exchange_code(&self) -> &'static str {
        code(self.exchange(), self.kind())
    }

    pub fn symbol(&self) -> &str {
        match self {
            Self::IndexSpot(index)
            | Self::IndexOption { index, .. }
            | Self::IndexFuture { index, .. } => index.underlying.name(),
            Self::IndiaVix => INDIA_VIX,
            Self::Stock { symbol }
            | Self::StockFuture { symbol, .. }
            | Self::StockOption { symbol, .. } => symbol,
        }
    }

    pub fn expiry(&self) -> Option<Date> {
        match self {
            Self::IndexOption { expiry, .. }
            | Self::IndexFuture { expiry, .. }
            | Self::StockFuture { expiry, .. }
            | Self::StockOption { expiry, .. } => Some(*expiry),
            Self::IndexSpot(_) | Self::IndiaVix | Self::Stock { .. } => None,
        }
    }

    pub fn strike_paise(&self) -> i64 {
        match self {
            Self::IndexOption { strike_paise, .. } | Self::StockOption { strike_paise, .. } => {
                *strike_paise
            }
            _ => 0,
        }
    }

    pub fn side(&self) -> Option<Side> {
        match self {
            Self::IndexOption { side, .. } | Self::StockOption { side, .. } => Some(*side),
            _ => None,
        }
    }

    pub fn spelling(&self) -> String {
        let mut fields = vec![
            self.kind().prefix().to_string(),
            self.exchange_code().to_string(),
            self.symbol().to_string(),
        ];
        fields.extend(self.expiry().map(|expiry| expiry.to_string()));
        if let Some(side) = self.side() {
            fields.push(self.strike_paise().to_string());
            fields.push(side_name(side).to_string());
        }
        fields.join(SEPARATOR)
    }

    pub fn parse(spelled: &str) -> Option<Self> {
        let fields: Vec<&str> = spelled.split(SEPARATOR).collect();
        let [prefix, exchange, symbol, rest @ ..] = fields.as_slice() else {
            return None;
        };
        let (expiry, strike_paise, side) = match rest {
            [] => ("", 0, 0),
            [expiry] => (*expiry, 0, 0),
            [expiry, strike, side] => (
                *expiry,
                strike.parse().ok()?,
                [Side::Call, Side::Put]
                    .into_iter()
                    .find(|known| side_name(*known) == *side)
                    .map(|known| side_code(Some(known)))?,
            ),
            _ => return None,
        };
        let classified = Underlying::from_name(symbol)
            .and_then(Index::classified)
            .is_some();
        let kind = match *prefix {
            "IDX" if *symbol == INDIA_VIX => SecurityKind::IndiaVix,
            "IDX" => SecurityKind::IndexSpot,
            "OPT" if classified => SecurityKind::IndexOption,
            "OPT" => SecurityKind::StockOption,
            "FUT" if classified => SecurityKind::IndexFuture,
            "FUT" => SecurityKind::StockFuture,
            "EQ" => SecurityKind::Stock,
            _ => return None,
        };
        let key = Self::from_parts(&KeyParts {
            kind: kind.code(),
            exchange,
            symbol,
            expiry,
            strike_paise,
            side,
        })
        .ok()?;
        (key.spelling() == spelled).then_some(key)
    }

    pub fn from_parts(parts: &KeyParts<'_>) -> Result<Self, BadRecord> {
        let kind = SecurityKind::from_code(parts.kind).ok_or(BadRecord::KeyParts(
            "the kind of security is none of 1 to 7",
        ))?;
        let expiry = match parts.expiry {
            "" => None,
            text => Some(parse_date(text).ok_or(BadRecord::KeyParts(
                "the expiry is not a date written YYYY-MM-DD",
            ))?),
        };
        let side = match parts.side {
            0 => None,
            1 => Some(Side::Call),
            2 => Some(Side::Put),
            _ => return Err(BadRecord::KeyParts("the side is none of 0, 1 or 2")),
        };
        let option = matches!(kind, SecurityKind::IndexOption | SecurityKind::StockOption);
        if option && parts.strike_paise <= 0 {
            return Err(BadRecord::KeyParts("an option's strike is not above 0"));
        }
        if !option && parts.strike_paise != 0 {
            return Err(BadRecord::KeyParts("only an option has a strike"));
        }
        let exchange = Exchange::ALL
            .into_iter()
            .find(|exchange| code(*exchange, kind) == parts.exchange)
            .ok_or(BadRecord::KeyParts(
                "the exchange is not one its kind of security is spelled with",
            ))?;
        if exchange_of(kind.underlying_kind(), parts.symbol).is_some_and(|row| row != exchange) {
            return Err(BadRecord::KeyParts(
                "the exchange is not the one the classifier gives its underlying",
            ));
        }
        Self::of_kind(
            kind,
            parts.symbol,
            exchange,
            expiry,
            parts.strike_paise,
            side,
        )
    }

    fn of_kind(
        kind: SecurityKind,
        symbol: &str,
        exchange: Exchange,
        expiry: Option<Date>,
        strike_paise: i64,
        side: Option<Side>,
    ) -> Result<Self, BadRecord> {
        let index = |symbol: &str| -> Result<Index, BadRecord> {
            let underlying = Underlying::from_name(symbol).ok_or(BadRecord::KeyParts(
                "the symbol is not an underlying's name of capital letters and digits",
            ))?;
            Ok(Index {
                underlying,
                exchange,
            })
        };
        match (kind, expiry, side) {
            (SecurityKind::IndexSpot, None, None) => Ok(Self::IndexSpot(index(symbol)?)),
            (SecurityKind::IndiaVix, None, None) if symbol == INDIA_VIX => Ok(Self::IndiaVix),
            (SecurityKind::IndiaVix, None, None) => {
                Err(BadRecord::KeyParts("India VIX's symbol is INDIAVIX"))
            }
            (SecurityKind::IndexOption, Some(expiry), Some(side)) => Ok(Self::IndexOption {
                index: index(symbol)?,
                expiry,
                strike_paise,
                side,
            }),
            (SecurityKind::IndexFuture, Some(expiry), None) => Ok(Self::IndexFuture {
                index: index(symbol)?,
                expiry,
            }),
            (SecurityKind::Stock, None, None) => Ok(Self::Stock {
                symbol: tradingsymbol(symbol)?,
            }),
            (SecurityKind::StockFuture, Some(expiry), None) => Ok(Self::StockFuture {
                symbol: tradingsymbol(symbol)?,
                expiry,
            }),
            (SecurityKind::StockOption, Some(expiry), Some(side))
                if is_stock_option_symbol(symbol) =>
            {
                Ok(Self::StockOption {
                    symbol: symbol.to_string(),
                    expiry,
                    strike_paise,
                    side,
                })
            }
            (SecurityKind::StockOption, Some(_), Some(_)) => Err(BadRecord::KeyParts(
                "a stock option's tradingsymbol is not capital letters and digits, which the previous release reads",
            )),
            _ => Err(BadRecord::KeyParts(
                "the expiry or the side does not fit the kind of security",
            )),
        }
    }
}

pub fn side_code(side: Option<Side>) -> u8 {
    match side {
        None => 0,
        Some(Side::Call) => 1,
        Some(Side::Put) => 2,
    }
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Call => "CE",
        Side::Put => "PE",
    }
}

fn code(exchange: Exchange, kind: SecurityKind) -> &'static str {
    if kind.on_derivatives_segment() {
        exchange.derivatives_segment()
    } else {
        exchange.name()
    }
}

fn always_classified(kind: UnderlyingKind, name: &str) -> Exchange {
    exchange_of(kind, name).expect("the classifier has a row for India VIX and one for every stock")
}

pub fn is_stock_option_symbol(symbol: &str) -> bool {
    Underlying::from_name(symbol).is_some()
}

pub fn is_tradingsymbol(symbol: &str) -> bool {
    !symbol.is_empty() && !symbol.contains(SEPARATOR)
}

fn tradingsymbol(symbol: &str) -> Result<String, BadRecord> {
    if !is_tradingsymbol(symbol) {
        return Err(BadRecord::KeyParts(
            "a tradingsymbol is empty or holds a colon",
        ));
    }
    Ok(symbol.to_string())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/key.rs"]
mod tests;
