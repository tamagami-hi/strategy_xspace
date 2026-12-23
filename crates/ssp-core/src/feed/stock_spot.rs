use crate::candles::equity::{EquityLists, Held};
use time::Date;

const NO_CASH_CANDLE: &str = "no_cash_candle";
const UNREAD: &str = "unread";
const REFUSED: &str = "refused";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockSpot {
    Held,
    NoCash,
    Unread,
    Refused,
}

impl StockSpot {
    pub fn of(lists: &EquityLists, file: bool, name: &str, day: Date) -> Self {
        if !file {
            return Self::NoCash;
        }
        match lists.held(day, name) {
            Held::Listed => Self::Held,
            Held::NotListed => Self::NoCash,
            Held::Refused(_) => Self::Refused,
            Held::Unread => Self::Unread,
        }
    }

    pub fn shown(self) -> Option<bool> {
        match self {
            Self::Held => Some(true),
            Self::NoCash => Some(false),
            Self::Unread | Self::Refused => None,
        }
    }

    pub fn unknown(self) -> Option<&'static str> {
        match self {
            Self::Held => None,
            Self::NoCash => Some(NO_CASH_CANDLE),
            Self::Unread => Some(UNREAD),
            Self::Refused => Some(REFUSED),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/feed/stock_spot.rs"]
mod tests;
