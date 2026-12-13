use super::order::Pending;
use super::quote::Quote;
use crate::results::fills::{FillReason, Side};
use crate::tables::InstrumentKind;

pub const OPTION_MINIMUM_PAISE: i64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Model {
    Touch { delay_seconds: u64 },
    Ltp,
    Candle { slippage_paise: u32 },
}

impl Model {
    pub const NEXT_TOUCH: Self = Self::Touch { delay_seconds: 1 };
    pub const SAME_TOUCH: Self = Self::Touch { delay_seconds: 0 };
    const NEXT_FRAME: u64 = 1;

    pub fn latency(self) -> u64 {
        match self {
            Self::Touch { delay_seconds } => delay_seconds,
            Self::Ltp => 0,
            Self::Candle { .. } => Self::NEXT_FRAME,
        }
    }

    pub fn latency_of(self, opens: bool, reason: FillReason) -> u64 {
        match self {
            Self::Candle { .. } if !opens && reason != FillReason::TimeExit => 0,
            model => model.latency(),
        }
    }

    pub fn due(self, pending: &Pending) -> u64 {
        match self {
            Self::Candle { .. } => pending.due.unwrap_or(pending.ready()),
            Self::Touch { .. } | Self::Ltp => pending.ready() + pending.latency(self),
        }
    }

    pub fn falls_back_to_decision_touch(self) -> bool {
        matches!(self, Self::Touch { delay_seconds } if delay_seconds > 0)
    }

    pub fn price(self, quote: &Quote, side: Side) -> Option<(i64, Option<u64>)> {
        match self {
            Self::Touch { .. } => quote
                .touch(side)
                .map(|(price, displayed)| (price, Some(displayed))),
            Self::Ltp => quote.ltp.map(|price| (price, None)),
            Self::Candle { slippage_paise } => {
                let moved = i64::from(slippage_paise);
                let price = match side {
                    Side::Buy => quote.ltp?.checked_add(moved),
                    Side::Sell => quote.ltp?.checked_sub(moved),
                };
                price.map(|price| (price, None))
            }
        }
    }

    pub fn sale_floor(self, side: Side, kind: InstrumentKind, ltp: Option<i64>) -> Option<i64> {
        match self {
            Self::Candle { .. } => option_sale_floor(side, kind, ltp),
            Self::Touch { .. } | Self::Ltp => None,
        }
    }
}

pub fn option_sale_floor(side: Side, kind: InstrumentKind, price: Option<i64>) -> Option<i64> {
    let floored = side == Side::Sell && kind.is_option();
    floored.then_some(OPTION_MINIMUM_PAISE.min(price?))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/fill.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/delay.rs"]
mod delay_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/candle.rs"]
mod candle_tests;
