use crate::archive::chain::columns::Side;
use crate::exchange::{self, UnderlyingKind, exchange_of};
use crate::instrument::error::KeyError;
use crate::instrument::symbol::Symbol;
use crate::results::table::{date_days, days_date};
use std::fmt;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Idx,
    Eq,
    Fut,
    Opt,
    Sfut,
    Sopt,
}

impl Kind {
    pub const ALL: [Self; 6] = [
        Self::Idx,
        Self::Eq,
        Self::Fut,
        Self::Opt,
        Self::Sfut,
        Self::Sopt,
    ];

    pub fn prefix(self) -> &'static str {
        match self {
            Self::Idx => "IDX",
            Self::Eq => "EQ",
            Self::Fut => "FUT",
            Self::Opt => "OPT",
            Self::Sfut => "SFUT",
            Self::Sopt => "SOPT",
        }
    }

    pub fn from_prefix(prefix: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.prefix() == prefix)
    }

    pub fn is_index(self) -> bool {
        matches!(self, Self::Idx | Self::Fut | Self::Opt)
    }

    pub fn is_derivative(self) -> bool {
        !matches!(self, Self::Idx | Self::Eq)
    }

    pub fn is_option(self) -> bool {
        matches!(self, Self::Opt | Self::Sopt)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Exchange {
    Nse,
    Bse,
    Nfo,
    Bfo,
}

impl Exchange {
    pub const ALL: [Self; 4] = [Self::Nse, Self::Bse, Self::Nfo, Self::Bfo];

    pub fn name(self) -> &'static str {
        match self {
            Self::Nse => "NSE",
            Self::Bse => "BSE",
            Self::Nfo => "NFO",
            Self::Bfo => "BFO",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|exchange| exchange.name() == name)
    }

    pub fn venue(self) -> exchange::Exchange {
        match self {
            Self::Nse | Self::Nfo => exchange::Exchange::Nse,
            Self::Bse | Self::Bfo => exchange::Exchange::Bse,
        }
    }

    pub fn cash(venue: exchange::Exchange) -> Self {
        match venue {
            exchange::Exchange::Nse => Self::Nse,
            exchange::Exchange::Bse => Self::Bse,
        }
    }

    pub fn derivatives(venue: exchange::Exchange) -> Self {
        match venue {
            exchange::Exchange::Nse => Self::Nfo,
            exchange::Exchange::Bse => Self::Bfo,
        }
    }

    pub fn is_derivatives(self) -> bool {
        matches!(self, Self::Nfo | Self::Bfo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OptionSide {
    None,
    Ce,
    Pe,
}

impl OptionSide {
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Ce => "CE",
            Self::Pe => "PE",
        }
    }
}

impl From<Side> for OptionSide {
    fn from(side: Side) -> Self {
        match side {
            Side::Call => Self::Ce,
            Side::Put => Self::Pe,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InstrumentKey {
    kind: Kind,
    exchange: Exchange,
    name: Symbol,
    expiry: u16,
    strike_paise: u32,
    side: OptionSide,
}

impl InstrumentKey {
    pub fn new(
        kind: Kind,
        exchange: Exchange,
        name: &str,
        expiry: Option<Date>,
        strike_paise: i64,
        side: OptionSide,
    ) -> Result<Self, KeyError> {
        if exchange.is_derivatives() != kind.is_derivative() {
            return Err(KeyError::Malformed { field: "exchange" });
        }
        let name = Symbol::new(name)?;
        let expiry = match (kind.is_derivative(), expiry) {
            (false, None) => 0,
            (true, Some(date)) => u16::try_from(date_days(date))
                .ok()
                .filter(|days| *days > 0)
                .ok_or(KeyError::OutOfRange { field: "expiry" })?,
            _ => return Err(KeyError::Malformed { field: "expiry" }),
        };
        let strike_paise = match (kind.is_option(), strike_paise) {
            (false, 0) => 0,
            (true, paise) => u32::try_from(paise).ok().filter(|paise| *paise > 0).ok_or(
                KeyError::OutOfRange {
                    field: "strike_paise",
                },
            )?,
            (false, _) => {
                return Err(KeyError::Malformed {
                    field: "strike_paise",
                });
            }
        };
        if kind.is_option() == (side == OptionSide::None) {
            return Err(KeyError::Malformed { field: "side" });
        }
        Ok(Self {
            kind,
            exchange,
            name,
            expiry,
            strike_paise,
            side,
        })
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn exchange(&self) -> Exchange {
        self.exchange
    }

    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    pub fn expiry(&self) -> Option<Date> {
        (self.expiry != 0)
            .then(|| days_date("expiry", i32::from(self.expiry)).ok())
            .flatten()
    }

    pub fn strike_paise(&self) -> u32 {
        self.strike_paise
    }

    pub fn side(&self) -> OptionSide {
        self.side
    }

    pub fn venue(&self) -> exchange::Exchange {
        self.exchange.venue()
    }

    pub fn check_kind(&self) -> Result<(), KeyError> {
        let index = exchange_of(UnderlyingKind::Index, self.name()).is_some();
        if index == self.kind.is_index() {
            return Ok(());
        }
        Err(KeyError::KindMismatch {
            name: self.name,
            kind: self.kind,
            index,
        })
    }
}

impl fmt::Debug for InstrumentKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/instrument/key.rs"]
mod tests;
